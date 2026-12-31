//! Reading Edenred meal cards (spec 10, "Sync"): what each card holds and its
//! last movements, insert only.
//!
//! Every sync signs in with the `rememberMeToken` and the PIN; the token it gets
//! lives in memory until the sync ends. Edenred gives at most the 60 newest
//! movements, without ids: each gets one hashed from what it is, and the balance
//! it carries says whether any is missing. One sync of a connection runs at a
//! time, and each card commits on its own.

use std::{slice, sync::Arc, time::Duration};

use chrono::{DateTime, NaiveDate, Utc};
use rahvo_domain::{
    bank::Status,
    edenred::{self as domain, Health, Link, Missing, MovementKind, Trouble},
    flow::Flow,
    record, sync,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    CURRENCY, Card, CardMovements, Edenred, Error, ErrorKind, Jar, PinSignIn, Refusal, Secret,
    add_account, client::decimal, known_accounts, provider_account_id, seal_card,
};
use crate::{
    ApiError,
    month::load::unexpected,
    sync::{Synced, Trigger, hex, lock_key, no_connection},
    vault::{EDENRED_PIN, EDENRED_REMEMBER_TOKEN, Place, VaultError},
};

/// How often the scheduler looks for connections that are due.
const SCHEDULER_EVERY: Duration = Duration::from_secs(60);

/// Syncs every Edenred connection whose scheduled slot came, once a minute, for
/// as long as the server runs.
pub fn schedule(pool: PgPool, service: Arc<Edenred>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(SCHEDULER_EVERY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            if let Err(error) = scheduled(&pool, &service).await {
                tracing::warn!("scheduled Edenred syncs: {error}");
            }
        }
    });
}

/// Syncs, one after the other, the connections that are due now: none during
/// Edenred's nightly maintenance, nor one that must sign in again.
pub async fn scheduled(pool: &PgPool, service: &Edenred) -> Result<usize, sqlx::Error> {
    let candidates: Vec<(Uuid, Uuid, Option<DateTime<Utc>>, i32)> = sqlx::query_as(
        "SELECT c.user_id, c.id, c.scheduled_at, c.sync_offset FROM connections c
         JOIN edenred_connections e ON e.user_id = c.user_id AND e.id = c.id
         WHERE c.removed_at IS NULL AND c.status NOT IN ('revoked', 'reauth_required')
           AND e.remember_token_sealed IS NOT NULL AND e.pin_sealed IS NOT NULL
         ORDER BY c.scheduled_at NULLS FIRST, c.id",
    )
    .fetch_all(pool)
    .await?;
    let mut count = 0;
    for (user_id, id, last, offset) in candidates {
        // Asked each time: the syncs before it may have taken until the night.
        if !domain::due(last, service.now(), i64::from(offset)) {
            continue;
        }
        count += 1;
        if let Err(error) = run(pool, service, user_id, id, Trigger::Scheduled).await {
            tracing::warn!("a scheduled Edenred sync failed: {}", error.code());
        }
    }
    Ok(count)
}

/* ----------------------------------------------------------------- run */

/// Why reading stopped.
enum Stop {
    /// For the run and the connection.
    Trouble(Trouble),
    /// The connection signed in again or was removed meanwhile: this sync has
    /// nothing to say.
    Superseded,
    Failed(ApiError),
}

impl From<Trouble> for Stop {
    fn from(trouble: Trouble) -> Self {
        Self::Trouble(trouble)
    }
}

impl From<ApiError> for Stop {
    fn from(error: ApiError) -> Self {
        Self::Failed(error)
    }
}

impl From<sqlx::Error> for Stop {
    fn from(error: sqlx::Error) -> Self {
        Self::Failed(error.into())
    }
}

#[derive(sqlx::FromRow)]
struct ConnectionRow {
    status: String,
    failing_since: Option<DateTime<Utc>>,
    maintenance_since: Option<DateTime<Utc>>,
    changed_runs: i32,
    remember_token_sealed: Option<Vec<u8>>,
    pin_sealed: Option<Vec<u8>>,
    signed_in_at: DateTime<Utc>,
}

/// What Edenred asks for: the three steps again.
pub(crate) fn sign_in_again() -> ApiError {
    ApiError::conflict(
        "edenred_sign_in_again",
        "Edenred asks you to sign in again before this card can sync",
    )
}

/// Syncs every card of a connection.
pub async fn run(
    pool: &PgPool,
    service: &Edenred,
    user_id: Uuid,
    connection_id: Uuid,
    trigger: Trigger,
) -> Result<Synced, ApiError> {
    // Held until this sync ends, as for a bank's.
    let mut lock = pool.begin().await?;
    let locked: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1)")
        .bind(lock_key(connection_id))
        .fetch_one(&mut *lock)
        .await?;
    if !locked {
        if trigger == Trigger::Scheduled {
            return Ok(Synced::Merged);
        }
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(lock_key(connection_id))
            .execute(&mut *lock)
            .await?;
        if trigger == Trigger::OnDemand {
            // The one that ran is worth as much. After a sign-in it isn't: that
            // one may have used the old token.
            return Ok(Synced::Merged);
        }
    }

    let connection: ConnectionRow = sqlx::query_as(
        "SELECT c.status, c.failing_since, e.maintenance_since, e.changed_runs,
                e.remember_token_sealed, e.pin_sealed, e.signed_in_at
         FROM connections c
         JOIN edenred_connections e ON e.user_id = c.user_id AND e.id = c.id
         WHERE c.user_id = $1 AND c.id = $2 AND c.removed_at IS NULL",
    )
    .bind(user_id)
    .bind(connection_id)
    .fetch_optional(&mut *lock)
    .await?
    .ok_or_else(no_connection)?;
    let status = Status::parse(&connection.status)
        .ok_or_else(|| unexpected("status", &connection.status))?;
    if status.is_over() {
        return Err(sign_in_again());
    }
    let (Some(remember), Some(pin)) = (&connection.remember_token_sealed, &connection.pin_sealed)
    else {
        return Err(sign_in_again());
    };
    if trigger != Trigger::OnDemand {
        sqlx::query("UPDATE connections SET scheduled_at = $3 WHERE user_id = $1 AND id = $2")
            .bind(user_id)
            .bind(connection_id)
            .bind(service.now())
            .execute(pool)
            .await?;
    }

    let reader = Reader {
        pool,
        service,
        user_id,
        connection_id,
        signed_in_at: connection.signed_in_at,
        trigger,
        started: service.now(),
    };
    let remember = open(
        service,
        &mut lock,
        EDENRED_REMEMBER_TOKEN.of(connection_id),
        remember,
    )
    .await?;
    let pin = open(service, &mut lock, EDENRED_PIN.of(connection_id), pin).await?;
    let trouble = match (remember, pin) {
        (Some(remember), Some(pin)) => match reader.read(&remember, &pin).await {
            Ok(trouble) => trouble,
            Err(Stop::Trouble(trouble)) => {
                reader.write_failed_run(None, trouble.code()).await?;
                Some(trouble)
            }
            Err(Stop::Superseded) => return Ok(superseded()),
            Err(Stop::Failed(error)) => return Err(error),
        },
        // The master key was lost and with it these: only the setup helps.
        _ => {
            reader
                .write_failed_run(None, Trouble::KeyLost.code())
                .await?;
            Some(Trouble::KeyLost)
        }
    };

    let before = Health {
        status,
        failing_since: connection.failing_since,
        maintenance_since: connection.maintenance_since,
        changed_runs: u32::try_from(connection.changed_runs).unwrap_or(0),
        last_error: None,
    };
    if !reader.finish(before, trouble).await? {
        return Ok(superseded());
    }
    sqlx::query(
        "DELETE FROM sync_runs WHERE user_id = $1 AND finished_at < now() - make_interval(days => $2)",
    )
    .bind(user_id)
    .bind(i32::try_from(sync::RUNS_KEPT_DAYS).unwrap_or(i32::MAX))
    .execute(pool)
    .await?;
    crate::transfers::recompute_user(pool, user_id).await?;
    lock.commit().await?;
    Ok(Synced::Done)
}

fn superseded() -> Synced {
    tracing::info!("an Edenred sync stopped: its connection signed in again or was removed");
    Synced::Merged
}

/// Opens one of the two secrets. `None` when the key that sealed it is lost.
async fn open(
    service: &Edenred,
    db: &mut PgConnection,
    place: Place,
    sealed: &[u8],
) -> Result<Option<Secret>, ApiError> {
    match service.vault.open(db, place, sealed).await {
        Ok(plain) => String::from_utf8(plain)
            .map(|text| Some(Secret::new(text)))
            .map_err(|_| ApiError::internal()),
        Err(VaultError::UnknownDataKey) => Ok(None),
        Err(error) => {
            tracing::error!("cannot open what signs an Edenred connection in: {error}");
            Err(ApiError::internal())
        }
    }
}

/* ------------------------------------------------------------- failures */

/// What an error means for the sync. A refusal means the person has to sign in
/// again, except where Edenred only says something about the call.
fn trouble(error: &Error, nightly: bool) -> Trouble {
    match error.kind {
        ErrorKind::Unavailable | ErrorKind::Maintenance if nightly => Trouble::Nightly,
        ErrorKind::Unavailable => Trouble::Network,
        ErrorKind::Maintenance => Trouble::Maintenance,
        ErrorKind::Changed => Trouble::Changed,
        ErrorKind::Refused(refusal) => match error.status {
            Some(429) => Trouble::RateLimited,
            // 400 may be how it says a PIN is wrong: never tried twice.
            Some(400 | 401 | 403 | 423) => Trouble::SignInAgain,
            _ if refusal == Refusal::Locked => Trouble::SignInAgain,
            _ => Trouble::Changed,
        },
    }
}

/// The tries of one call.
struct Tries<'a> {
    service: &'a Edenred,
    waits: slice::Iter<'a, Duration>,
}

impl<'a> Tries<'a> {
    fn new(service: &'a Edenred) -> Self {
        Self {
            service,
            waits: service.retry_delays.iter(),
        }
    }

    /// Waits before another try, or says why there is none.
    async fn again(&mut self, error: &Error) -> Result<(), Trouble> {
        let trouble = trouble(error, domain::is_nightly_maintenance(self.service.now()));
        match self.waits.next() {
            Some(wait) if trouble.retries() => {
                tracing::info!("syncing, trying again: {error}");
                tokio::time::sleep(*wait).await;
                Ok(())
            }
            _ => {
                tracing::warn!("syncing failed: {error}");
                Err(trouble)
            }
        }
    }
}

/* --------------------------------------------------------------- reading */

/// One sync of one connection.
struct Reader<'a> {
    pool: &'a PgPool,
    service: &'a Edenred,
    user_id: Uuid,
    connection_id: Uuid,
    /// Which sign-in this sync uses.
    signed_in_at: DateTime<Utc>,
    trigger: Trigger,
    started: DateTime<Utc>,
}

/// The account of a card being synced.
#[derive(sqlx::FromRow)]
struct Target {
    id: Uuid,
    provider_account_id: String,
    history_start: Option<NaiveDate>,
}

impl Reader<'_> {
    /// Signs in and reads every card. What went wrong with some of them comes
    /// back; what stops the whole sync is an error.
    async fn read(&self, remember: &Secret, pin: &Secret) -> Result<Option<Trouble>, Stop> {
        let api = &self.service.api;
        let mut jar = Jar::default();
        let mut tries = Tries::new(self.service);
        let token = loop {
            match api.sign_in_with_pin(&mut jar, remember, pin).await {
                Ok(PinSignIn::Token(token)) => break token,
                Ok(PinSignIn::Challenge) => return Err(Trouble::SignInAgain.into()),
                Err(error) => tries.again(&error).await?,
            }
        };
        let mut tries = Tries::new(self.service);
        let cards = loop {
            match api.cards(&mut jar, &token).await {
                Ok(cards) => break cards,
                Err(error) => tries.again(&error).await?,
            }
        };
        let meal: Vec<Card> = cards
            .into_iter()
            .filter(|card| domain::is_meal_card(&card.product_type))
            .collect();
        let targets = self.keep_cards(&meal).await?;

        let mut found = None;
        for (card, target) in &targets {
            let mut tries = Tries::new(self.service);
            let stopped = loop {
                match api.movements(&mut jar, &token, &card.id).await {
                    Ok(movements) => match self.store(card, target, movements).await {
                        Ok(()) => break None,
                        Err(Stop::Trouble(trouble)) => break Some(trouble),
                        Err(stop) => return Err(stop),
                    },
                    // Signed in, and only this card is refused: it is about the
                    // card, blocked or cancelled, and not the connection.
                    Err(error) if matches!(error.status, Some(403 | 404 | 410)) => {
                        tracing::info!("a meal card gives no movements: {error}");
                        self.write_failed_run(Some(target), "card_refused").await?;
                        break None;
                    }
                    Err(error) => {
                        if let Err(trouble) = tries.again(&error).await {
                            break Some(trouble);
                        }
                    }
                }
            };
            if let Some(trouble) = stopped {
                self.write_failed_run(Some(target), trouble.code()).await?;
                found = found.or(Some(trouble));
                // Only an answer Rahvo can't read may be about this card alone.
                if trouble != Trouble::Changed {
                    return Ok(Some(trouble));
                }
            }
        }
        Ok(found)
    }

    /// Begins to write: `false` when the connection signed in again or was removed
    /// since this sync read it. Until `db` ends, neither can happen.
    async fn claim(&self, db: &mut PgConnection) -> Result<bool, sqlx::Error> {
        crate::transfers::lock(db, self.user_id).await?;
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM edenred_connections
                            WHERE user_id = $1 AND id = $2 AND signed_in_at = $3)",
        )
        .bind(self.user_id)
        .bind(self.connection_id)
        .bind(self.signed_in_at)
        .fetch_one(db)
        .await
    }

    /// The accounts of the cards Edenred lists. A new meal card gets one; one
    /// that is gone is marked, and kept.
    async fn keep_cards<'c>(&self, cards: &'c [Card]) -> Result<Vec<(&'c Card, Target)>, Stop> {
        let ids: Vec<String> = cards.iter().map(provider_account_id).collect();
        let mut tx = self.pool.begin().await?;
        if !self.claim(&mut tx).await? {
            return Err(Stop::Superseded);
        }
        let known = known_accounts(&mut tx, self.user_id, &ids).await?;
        for (card, provider_id) in cards.iter().zip(&ids) {
            let account = known
                .iter()
                .find(|known| &known.provider_account_id == provider_id);
            match account {
                Some(known) if known.connection_id == Some(self.connection_id) => {
                    seal_card(self.service, &mut tx, self.user_id, known.id, card).await?;
                }
                // Another connection reads it.
                Some(_) => {}
                None => {
                    add_account(
                        self.service,
                        &mut tx,
                        self.user_id,
                        self.connection_id,
                        card,
                        provider_id,
                    )
                    .await?;
                    tracing::info!("an Edenred login has a new meal card");
                }
            }
        }
        sqlx::query(
            "UPDATE accounts SET shared = (provider_account_id = ANY($3))
             WHERE user_id = $1 AND connection_id = $2 AND provider_account_id IS NOT NULL",
        )
        .bind(self.user_id)
        .bind(self.connection_id)
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
        let mut accounts: Vec<Target> = sqlx::query_as(
            "SELECT id, provider_account_id, history_start FROM accounts
             WHERE user_id = $1 AND connection_id = $2 AND provider_account_id = ANY($3)
             ORDER BY created_at, id",
        )
        .bind(self.user_id)
        .bind(self.connection_id)
        .bind(&ids)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let mut targets = Vec::with_capacity(accounts.len());
        for (card, provider_id) in cards.iter().zip(&ids) {
            if let Some(at) = accounts
                .iter()
                .position(|account| &account.provider_account_id == provider_id)
            {
                targets.push((card, accounts.remove(at)));
            }
        }
        Ok(targets)
    }

    /// Writes what came for one card.
    async fn store(&self, card: &Card, target: &Target, answer: CardMovements) -> Result<(), Stop> {
        let mut unread: Vec<Value> = Vec::new();
        let mut movements: Vec<Movement> = Vec::new();
        let received = answer.movements.len();
        for item in answer.movements {
            match read_movement(&card.id, &item) {
                Some(movement) => movements.push(movement),
                None => unread.push(item),
            }
        }
        if movements.is_empty() && !unread.is_empty() {
            tracing::warn!("Edenred gives movements in a way Rahvo can't read");
            return Err(Trouble::Changed.into());
        }
        oldest_first(&mut movements);
        for movement in &movements {
            if let MovementKind::Other(kind) = movement.kind {
                tracing::info!("an Edenred movement of a type without a name: {kind}");
            }
        }
        let links: Vec<Link> = movements.iter().map(|movement| movement.link).collect();

        let mut tx = self.pool.begin().await?;
        if !self.claim(&mut tx).await? {
            return Err(Stop::Superseded);
        }
        let fell_out = match movements.first() {
            Some(oldest) => self
                .newest_stored(&mut tx, target)
                .await?
                .filter(|(at, _)| *at < oldest.at)
                .and_then(|(_, newest)| domain::missing_between(&newest, &oldest.link)),
            None => None,
        };
        let broken = domain::missing_in(&links);
        let inserted = self.insert(&mut tx, target, &movements).await?;
        self.store_gaps(&mut tx, target, &links, fell_out, &broken)
            .await?;

        let today = domain::booked_on(self.started);
        sqlx::query(
            "INSERT INTO balance_snapshots
                 (user_id, account_id, source, amount_minor, currency, reference_date,
                  balance_type, anchor)
             VALUES ($1, $2, 'import', $3, $4, $5, 'available', true)",
        )
        .bind(self.user_id)
        .bind(target.id)
        .bind(answer.available_minor)
        .bind(CURRENCY)
        .bind(today)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE accounts SET history_start = COALESCE(history_start, $3), synced_at = $4
             WHERE user_id = $1 AND id = $2",
        )
        .bind(self.user_id)
        .bind(target.id)
        .bind(links.first().map_or(today, |oldest| oldest.on))
        .bind(self.started)
        .execute(&mut *tx)
        .await?;

        self.write_run(
            &mut tx,
            Some(target),
            &Counts {
                from: links.first().map(|link| link.on),
                to: links.last().map(|link| link.on),
                received,
                inserted,
                known: movements.len() - inserted,
                balance_off_minor: links
                    .last()
                    .map(|newest| answer.available_minor - newest.balance_minor),
                chain_breaks: Some(broken.len() + usize::from(fell_out.is_some())),
                unread,
            },
            None,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// The newest movement stored of a card, and when it was.
    async fn newest_stored(
        &self,
        db: &mut PgConnection,
        target: &Target,
    ) -> Result<Option<(DateTime<Utc>, Link)>, ApiError> {
        // Every `at` is written the same way: the latest is the last one.
        let row: Option<(NaiveDate, i64, String, i64)> = sqlx::query_as(
            "SELECT booked_on, amount_minor, raw ->> 'at', (raw ->> 'balance_minor')::bigint
             FROM transactions
             WHERE user_id = $1 AND account_id = $2 AND source = 'import'
               AND raw ? 'at' AND raw ? 'balance_minor'
             ORDER BY raw ->> 'at' DESC, id LIMIT 1",
        )
        .bind(self.user_id)
        .bind(target.id)
        .fetch_optional(db)
        .await?;
        row.map(|(on, amount_minor, at, balance_minor)| {
            let at = domain::instant(&at).ok_or_else(|| unexpected("movement time", &at))?;
            Ok((
                at,
                Link {
                    on,
                    amount_minor,
                    balance_minor,
                },
            ))
        })
        .transpose()
    }

    /// Inserts the movements Rahvo doesn't have, and what the built-in rule says
    /// they are. Says how many they were.
    async fn insert(
        &self,
        db: &mut PgConnection,
        target: &Target,
        movements: &[Movement],
    ) -> Result<usize, sqlx::Error> {
        let mut rows = Rows::default();
        for movement in movements {
            rows.id.push(movement.id.clone());
            rows.booked_on.push(movement.link.on);
            rows.amount.push(movement.link.amount_minor);
            rows.description.push(movement.description.clone());
            rows.name.push(movement.merchant.clone());
            rows.raw.push(movement.raw.to_string());
            let flow: Option<Flow> = movement.kind.flow();
            rows.flow.push(flow.map(|flow| flow.as_str().to_owned()));
        }
        let inserted: Vec<Uuid> = sqlx::query_scalar(
            "INSERT INTO transactions
                 (user_id, account_id, currency, source, provider_tx_id, booked_on, amount_minor,
                  description, counterparty_name, raw)
             SELECT $1, $2, $3, 'import', r.id, r.booked_on, r.amount, r.description, r.name,
                    r.raw::jsonb
             FROM unnest($4::text[], $5::date[], $6::bigint[], $7::text[], $8::text[], $9::text[])
                  AS r(id, booked_on, amount, description, name, raw)
             ON CONFLICT (account_id, provider_tx_id) DO NOTHING
             RETURNING id",
        )
        .bind(self.user_id)
        .bind(target.id)
        .bind(CURRENCY)
        .bind(&rows.id)
        .bind(&rows.booked_on)
        .bind(&rows.amount)
        .bind(&rows.description)
        .bind(&rows.name)
        .bind(&rows.raw)
        .fetch_all(&mut *db)
        .await?;
        // Only of the new ones: the person may have said otherwise of the others.
        sqlx::query(
            "INSERT INTO transaction_flows (transaction_id, user_id, flow, source)
             SELECT t.id, t.user_id, r.flow, 'rule'
             FROM unnest($3::text[], $4::text[]) AS r(id, flow)
             JOIN transactions t
                 ON t.user_id = $1 AND t.account_id = $2 AND t.provider_tx_id = r.id
             WHERE r.flow IS NOT NULL AND t.id = ANY($5)
             ON CONFLICT (transaction_id) DO NOTHING",
        )
        .bind(self.user_id)
        .bind(target.id)
        .bind(&rows.id)
        .bind(&rows.flow)
        .bind(&inserted)
        .execute(db)
        .await?;
        Ok(inserted.len())
    }

    /// The days the balances say something is missing from. `fell_out` is what
    /// Edenred no longer gives since the last sync, for good; `broken` is what
    /// this answer lacks, which a later one may have.
    async fn store_gaps(
        &self,
        db: &mut PgConnection,
        target: &Target,
        links: &[Link],
        fell_out: Option<Missing>,
        broken: &[Missing],
    ) -> Result<(), sqlx::Error> {
        if let Some(oldest) = links.first() {
            sqlx::query(
                "DELETE FROM account_gaps
                 WHERE user_id = $1 AND account_id = $2 AND reason = 'missing_movement'
                   AND from_on >= $3",
            )
            .bind(self.user_id)
            .bind(target.id)
            .bind(oldest.on)
            .execute(&mut *db)
            .await?;
        }
        let fell_out = fell_out.map(|missing| {
            let reason = if self.trigger == Trigger::Renewal {
                "consent_lapsed"
            } else {
                "not_synced"
            };
            (missing, reason)
        });
        let broken = broken.iter().map(|missing| (*missing, "missing_movement"));
        for (missing, reason) in fell_out.into_iter().chain(broken) {
            tracing::info!("movements of a meal card are missing: a gap ({reason})");
            sqlx::query(
                "INSERT INTO account_gaps
                     (user_id, account_id, from_on, to_on, reason, unexplained_minor)
                 VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT DO NOTHING",
            )
            .bind(self.user_id)
            .bind(target.id)
            .bind(missing.from)
            .bind(missing.to)
            .bind(reason)
            .bind(missing.minor)
            .execute(&mut *db)
            .await?;
        }
        Ok(())
    }

    /* ------------------------------------------------------ what is left */

    /// The run of a card, or of a connection that failed before any.
    async fn write_failed_run(&self, target: Option<&Target>, code: &str) -> Result<(), ApiError> {
        let mut db = self.pool.acquire().await?;
        self.write_run(&mut db, target, &Counts::default(), Some(code))
            .await?;
        Ok(())
    }

    async fn write_run(
        &self,
        db: &mut PgConnection,
        target: Option<&Target>,
        counts: &Counts,
        error: Option<&str>,
    ) -> Result<(), sqlx::Error> {
        // A card seen before, in a connection made again, is renewed; one that
        // turned up in a later sync has its first.
        let trigger = match (target.map(|target| target.history_start), self.trigger) {
            (Some(None), _) => Trigger::First,
            (Some(Some(_)), Trigger::First) => Trigger::Renewal,
            (_, trigger) => trigger,
        };
        let number = |value: usize| i32::try_from(value).unwrap_or(i32::MAX);
        sqlx::query(
            "INSERT INTO sync_runs
                 (user_id, connection_id, account_id, trigger, date_from, date_to, started_at,
                  received, inserted, known, balance_off_minor, chain_breaks, error, unread)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14::jsonb)",
        )
        .bind(self.user_id)
        .bind(self.connection_id)
        .bind(target.map(|target| target.id))
        .bind(trigger.as_str())
        .bind(counts.from)
        .bind(counts.to)
        .bind(self.started)
        .bind(number(counts.received))
        .bind(number(counts.inserted))
        .bind(number(counts.known))
        .bind(counts.balance_off_minor)
        .bind(counts.chain_breaks.map(number))
        .bind(error)
        .bind(Value::Array(counts.unread.clone()).to_string())
        .execute(db)
        .await?;
        Ok(())
    }

    /// How the connection does after this sync. `false` when it signed in again or
    /// was removed meanwhile: an old PIN that is refused says nothing about the new
    /// one.
    async fn finish(&self, before: Health, trouble: Option<Trouble>) -> Result<bool, ApiError> {
        let now = self.service.now();
        let mut tx = self.pool.begin().await?;
        if !self.claim(&mut tx).await? {
            return Ok(false);
        }
        let after = match trouble {
            Some(trouble) => before.after(trouble, now),
            None => Some(Health::FINE),
        };
        // Nothing changes at night, when Edenred is always down.
        let Some(after) = after else {
            return Ok(true);
        };
        sqlx::query(
            "UPDATE connections
             SET status = $3, failing_since = $4, last_error = $5,
                 synced_at = COALESCE($6, synced_at)
             WHERE user_id = $1 AND id = $2",
        )
        .bind(self.user_id)
        .bind(self.connection_id)
        .bind(after.status.as_str())
        .bind(after.failing_since)
        .bind(after.last_error)
        .bind(trouble.is_none().then_some(now))
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE edenred_connections SET maintenance_since = $3, changed_runs = $4
             WHERE user_id = $1 AND id = $2",
        )
        .bind(self.user_id)
        .bind(self.connection_id)
        .bind(after.maintenance_since)
        .bind(i32::try_from(after.changed_runs).unwrap_or(i32::MAX))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        if after.status != before.status {
            tracing::info!("an Edenred connection is now {}", after.status.as_str());
        }
        Ok(true)
    }
}

/// What a run records.
#[derive(Default)]
struct Counts {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    received: usize,
    inserted: usize,
    known: usize,
    balance_off_minor: Option<i64>,
    chain_breaks: Option<usize>,
    unread: Vec<Value>,
}

/// Columns to insert many rows at once with `unnest`.
#[derive(Default)]
struct Rows {
    id: Vec<String>,
    booked_on: Vec<NaiveDate>,
    amount: Vec<i64>,
    description: Vec<String>,
    name: Vec<Option<String>>,
    raw: Vec<String>,
    flow: Vec<Option<String>>,
}

/* ------------------------------------------------------------ movements */

/// A movement as Rahvo stores it.
#[derive(Debug, Clone, PartialEq)]
struct Movement {
    id: String,
    at: DateTime<Utc>,
    kind: MovementKind,
    link: Link,
    description: String,
    merchant: Option<String>,
    raw: Value,
}

/// `None` when it can't be read.
fn read_movement(card_id: &Secret, item: &Value) -> Option<Movement> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Given {
        transaction_date: String,
        transaction_type: Value,
        #[serde(default)]
        transaction_name: Option<String>,
        amount: Value,
        balance: Value,
    }
    let given: Given = Deserialize::deserialize(item).ok()?;
    let minor = |value: &Value| sync::minor_units(&decimal(value)?, CURRENCY);
    let at = domain::instant(&given.transaction_date)?;
    let kind: i64 = decimal(&given.transaction_type)?.parse().ok()?;
    let (amount_minor, balance_minor) = (minor(&given.amount)?, minor(&given.balance)?);
    let description = given.transaction_name.unwrap_or_default().trim().to_owned();
    let identity = domain::movement_identity(card_id.expose(), at, amount_minor, balance_minor);
    Some(Movement {
        id: format!("e:{}", hex(&Sha256::digest(identity))),
        at,
        kind: MovementKind::of(kind),
        link: Link {
            on: record::date(domain::booked_on(at)).ok()?,
            amount_minor,
            balance_minor,
        },
        merchant: domain::merchant(&description),
        description,
        raw: json!({
            "at": domain::instant_text(at),
            "balance_minor": balance_minor,
            "movement": item,
        }),
    })
}

/// Edenred lists the newest first. Two of the same millisecond keep the order it
/// gives them.
fn oldest_first(movements: &mut [Movement]) {
    let newest_first = match (movements.first(), movements.last()) {
        (Some(first), Some(last)) => first.at > last.at,
        _ => false,
    };
    if newest_first {
        movements.reverse();
    }
    movements.sort_by_key(|movement| movement.at);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> Secret {
        Secret::new("invented-card")
    }

    fn movement(date: &str, amount: f64, balance: f64) -> Value {
        json!({
            "transactionDate": date,
            "transactionType": 4010,
            "transactionName": "Compra: CANTINA DO BAIRRO 9999-999 VILA EXEMPLO",
            "amount": amount,
            "balance": balance,
            "mcc": "5812",
        })
    }

    #[test]
    fn a_movement_is_read() {
        let item = movement("2026-07-09T23:30:31.207+0000", -9.80, 117.30);
        let read = read_movement(&card(), &item).unwrap();
        assert_eq!(read.link.on, "2026-07-10".parse().unwrap());
        assert_eq!(read.link.amount_minor, -980);
        assert_eq!(read.link.balance_minor, 11_730);
        assert_eq!(read.merchant.as_deref(), Some("CANTINA DO BAIRRO"));
        assert_eq!(read.raw["at"], "2026-07-09T23:30:31.207Z");
        assert_eq!(read.raw["movement"], item);
        assert!(read.id.starts_with("e:") && read.id.len() == 2 + 64);
        assert!(!read.raw.to_string().contains("invented-card"));
        // The same one, written another way, is the same.
        let mut other = item.clone();
        other["transactionDate"] = "2026-07-10T00:30:31.207+0100".into();
        other["amount"] = "-9.80".into();
        other["transactionType"] = "4010".into();
        assert_eq!(read_movement(&card(), &other).unwrap().id, read.id);
    }

    #[test]
    fn a_movement_without_what_it_needs_is_not_read() {
        for missing in ["transactionDate", "transactionType", "amount", "balance"] {
            let mut item = movement("2026-12-09T12:48:31.207+0000", -9.80, 117.30);
            item[missing] = Value::Null;
            assert_eq!(read_movement(&card(), &item), None, "{missing}");
        }
        assert_eq!(read_movement(&card(), &json!("a text")), None);
    }

    #[test]
    fn movements_are_put_in_the_order_they_happened() {
        let read = |date: &str, amount, balance| {
            read_movement(&card(), &movement(date, amount, balance)).unwrap()
        };
        let mut all = [
            read("2026-12-10T12:00:00.000+0000", -1.0, 7.0),
            read("2026-12-09T12:00:00.000+0000", -1.0, 8.0),
            read("2026-12-09T12:00:00.000+0000", -1.0, 9.0),
        ];
        oldest_first(&mut all);
        let balances = all.each_ref().map(|movement| movement.link.balance_minor);
        assert_eq!(balances, [900, 800, 700]);
        oldest_first(&mut all);
        let again = all.each_ref().map(|movement| movement.link.balance_minor);
        assert_eq!(again, balances);
    }

    #[test]
    fn an_error_says_what_to_do() {
        let error = |kind, status| Error {
            kind,
            endpoint: "POST /authenticate/pin",
            status,
            reason: None,
        };
        let refused = |status| error(ErrorKind::Refused(Refusal::Wrong), Some(status));
        for status in [400, 401, 403] {
            assert_eq!(trouble(&refused(status), false), Trouble::SignInAgain);
            // The night excuses nothing but silence.
            assert_eq!(trouble(&refused(status), true), Trouble::SignInAgain);
        }
        assert_eq!(trouble(&refused(429), false), Trouble::RateLimited);
        assert_eq!(trouble(&refused(404), false), Trouble::Changed);
        let down = error(ErrorKind::Unavailable, Some(502));
        assert_eq!(trouble(&down, false), Trouble::Network);
        assert_eq!(trouble(&down, true), Trouble::Nightly);
        let maintenance = error(ErrorKind::Maintenance, Some(307));
        assert_eq!(trouble(&maintenance, false), Trouble::Maintenance);
        assert_eq!(trouble(&maintenance, true), Trouble::Nightly);
        let changed = error(ErrorKind::Changed, Some(200));
        assert_eq!(trouble(&changed, true), Trouble::Changed);
    }
}
