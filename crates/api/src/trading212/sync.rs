//! Reading a Trading 212 account (spec 08, "Sync" and "What goes into the
//! record"). Two jobs: the **values** (what the account and each holding are
//! worth) and the **history** (cash movements, dividends, and the fills of
//! orders), which always reads the values too.
//!
//! Each page is stored as it comes, insert only, so a sync that stops half-way
//! keeps what it read. A history counts as read once its end was reached; until
//! then a sync reads all of it again. One sync of a connection runs at a time.

use std::{collections::HashSet, sync::Arc, time::Duration};

use api_types::bank as api;
use chrono::{DateTime, Local, NaiveDate, Utc};
use rahvo_domain::{
    bank::Status,
    investment::{
        EVERY_VALUE_DAYS, Movement, Side, VALUE_EVERY_SECONDS, dividend_description, minor,
        read_enough,
    },
    record,
    sync::{self, Failure},
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    CashMovement, Credentials, Dividend, Environment, Error, ErrorKind, HistoricalOrder, History,
    Trading212, Trading212Api, patient,
};
use crate::{
    ApiError,
    month::load::unexpected,
    sync::{Synced, lock_key},
    vault::{CONNECTION_CREDENTIALS, VaultError},
};

/// How often the scheduler looks for connections that are due.
const SCHEDULER_EVERY: Duration = Duration::from_secs(60);
/// The longest a sync waits for a rate limit to end.
const PATIENCE: Duration = Duration::from_secs(120);
/// Far more than anybody's history: a next page after this many is a mistake.
const MOST_PAGES: u32 = 5_000;

/// What started a sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Scheduled,
    OnDemand,
    /// Right after the account was connected.
    First,
    /// Right after its key was replaced.
    Renewal,
    /// The app opened: only the values.
    Opened,
}

impl Trigger {
    fn as_str(self) -> &'static str {
        match self {
            Self::Scheduled => "scheduled",
            Self::OnDemand => "on_demand",
            Self::First => "first",
            Self::Renewal => "renewal",
            Self::Opened => "opened",
        }
    }
}

/// Syncs every Trading 212 connection whose scheduled slot came, once a minute,
/// for as long as the server runs.
pub fn schedule(pool: PgPool, service: Arc<Trading212>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(SCHEDULER_EVERY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            if let Err(error) = scheduled(&pool, &service).await {
                tracing::warn!("scheduled Trading 212 syncs: {error}");
            }
        }
    });
}

/// Syncs, one after the other, the connections that are due now.
pub async fn scheduled(pool: &PgPool, service: &Trading212) -> Result<usize, sqlx::Error> {
    let now = Utc::now();
    let candidates: Vec<(Uuid, Uuid, Option<DateTime<Utc>>, i32)> = sqlx::query_as(
        "SELECT user_id, id, scheduled_at, sync_offset FROM connections
         WHERE credentials_sealed IS NOT NULL AND status NOT IN ('expired', 'revoked')
           AND (consent_expires_at IS NULL OR consent_expires_at > $1)
         ORDER BY scheduled_at NULLS FIRST, id",
    )
    .bind(now)
    .fetch_all(pool)
    .await?;
    let mut count = 0;
    for (user_id, id, last, offset) in candidates {
        if !sync::due(last, now, i64::from(offset)) {
            continue;
        }
        count += 1;
        if let Err(error) = run(pool, service, user_id, id, Trigger::Scheduled).await {
            tracing::warn!("a scheduled Trading 212 sync failed: {}", error.code());
        }
    }
    Ok(count)
}

/// The user's connections whose values may be read again because the app opened.
/// Taking one counts as reading it, so two windows don't both do it.
pub(super) async fn claim_values(pool: &PgPool, user_id: Uuid) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE connections SET value_asked_at = now()
         WHERE user_id = $1 AND credentials_sealed IS NOT NULL
           AND status NOT IN ('expired', 'revoked')
           AND (consent_expires_at IS NULL OR consent_expires_at > now())
           AND (value_asked_at IS NULL
                OR value_asked_at <= now() - make_interval(secs => $2))
         RETURNING id",
    )
    .bind(user_id)
    .bind(VALUE_EVERY_SECONDS as f64)
    .fetch_all(pool)
    .await
}

/* ------------------------------------------------------------- progress */

fn steps() -> [api::FirstSyncPart; 4] {
    [
        api::FirstSyncPart::Value,
        api::FirstSyncPart::Transactions,
        api::FirstSyncPart::Dividends,
        api::FirstSyncPart::Orders,
    ]
}

pub(super) fn begin_progress(service: &Trading212, connection_id: Uuid) {
    let steps = steps().map(|part| api::FirstSyncStep {
        part,
        state: api::FirstSyncState::Waiting,
        pages: 0,
        back_to: None,
    });
    service.progress.lock().expect("not poisoned").insert(
        connection_id,
        api::FirstSync {
            steps: steps.into(),
        },
    );
}

/// Forgets the progress of a first sync that ended.
pub(super) fn end_progress(service: &Trading212, connection_id: Uuid) {
    service
        .progress
        .lock()
        .expect("not poisoned")
        .remove(&connection_id);
}

/// Where a sync says how far it got. Only a first one is followed.
struct Progress<'a> {
    service: &'a Trading212,
    connection_id: Uuid,
}

impl Progress<'_> {
    fn set(&self, part: api::FirstSyncPart, change: impl FnOnce(&mut api::FirstSyncStep)) {
        let mut all = self.service.progress.lock().expect("not poisoned");
        if let Some(step) = all
            .get_mut(&self.connection_id)
            .and_then(|first| first.steps.iter_mut().find(|step| step.part == part))
        {
            change(step);
        }
    }
}

fn part_of(history: History) -> api::FirstSyncPart {
    match history {
        History::Transactions => api::FirstSyncPart::Transactions,
        History::Dividends => api::FirstSyncPart::Dividends,
        History::Orders => api::FirstSyncPart::Orders,
    }
}

/* ----------------------------------------------------------------- run */

/// What went wrong with one part of a sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Problem {
    failure: Failure,
    /// Stable, for the app to say in the person's language.
    code: &'static str,
    /// The key lacks a permission: no later try helps until it has it.
    lasting: bool,
}

impl Problem {
    fn new(failure: Failure, code: &'static str) -> Self {
        Self {
            failure,
            code,
            lasting: false,
        }
    }

    fn unexpected() -> Self {
        Self::new(Failure::Other, "unexpected_answer")
    }

    fn of(error: &Error) -> Self {
        match error.kind {
            ErrorKind::KeyRefused => Self::new(Failure::SessionEnded, "key_refused"),
            ErrorKind::Missing(scope) => Self {
                lasting: true,
                ..Self::new(Failure::Other, scope.missing_code())
            },
            ErrorKind::RateLimited(_) => Self::new(Failure::RateLimited, "rate_limited"),
            ErrorKind::Unavailable => Self::new(Failure::Network, "network"),
            ErrorKind::Refused | ErrorKind::Unexpected => Self::unexpected(),
        }
    }
}

/// Why reading stopped.
enum Stop {
    /// For the run and the connection.
    Problem(Problem),
    /// The key was replaced or erased meanwhile: this sync has nothing to say.
    Superseded,
    Failed(ApiError),
}

impl From<Problem> for Stop {
    fn from(problem: Problem) -> Self {
        Self::Problem(problem)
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
    consent_expires_at: Option<DateTime<Utc>>,
    environment: String,
    credentials_sealed: Vec<u8>,
    key_added_at: DateTime<Utc>,
}

/// Syncs a connection: the values when the app opened, everything otherwise.
pub async fn run(
    pool: &PgPool,
    service: &Trading212,
    user_id: Uuid,
    connection_id: Uuid,
    trigger: Trigger,
) -> Result<Synced, ApiError> {
    // Held until this sync ends, as for a bank's.
    let mut lock = pool.begin().await?;
    if matches!(trigger, Trigger::Scheduled | Trigger::Opened) {
        let locked: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1)")
            .bind(lock_key(connection_id))
            .fetch_one(&mut *lock)
            .await?;
        if !locked {
            // The one that runs is worth as much.
            return Ok(Synced::Merged);
        }
    } else {
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(lock_key(connection_id))
            .execute(&mut *lock)
            .await?;
    }

    let connection: Option<ConnectionRow> = sqlx::query_as(
        "SELECT status, consent_expires_at, environment, credentials_sealed, key_added_at
         FROM connections
         WHERE user_id = $1 AND id = $2 AND credentials_sealed IS NOT NULL",
    )
    .bind(user_id)
    .bind(connection_id)
    .fetch_optional(&mut *lock)
    .await?;
    let ended = || {
        ApiError::conflict(
            "trading212_key_needed",
            "This key ended or was refused: give Rahvo a new one to sync",
        )
    };
    let connection = connection.ok_or_else(ended)?;
    let status = Status::parse(&connection.status)
        .ok_or_else(|| unexpected("status", &connection.status))?
        .at(connection.consent_expires_at, Utc::now());
    if matches!(status, Status::Expired | Status::Revoked) {
        return Err(ended());
    }
    sqlx::query(
        "UPDATE connections
         SET value_asked_at = now(), scheduled_at = CASE WHEN $3 THEN now() ELSE scheduled_at END
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(connection_id)
    .bind(matches!(
        trigger,
        Trigger::Scheduled | Trigger::First | Trigger::Renewal
    ))
    .execute(pool)
    .await?;

    let account: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT id, currency FROM accounts WHERE user_id = $1 AND connection_id = $2
         ORDER BY created_at, id LIMIT 1",
    )
    .bind(user_id)
    .bind(connection_id)
    .fetch_optional(&mut *lock)
    .await?;
    let Some((account_id, currency)) = account else {
        tracing::warn!("a Trading 212 connection has no account");
        return Ok(Synced::Done);
    };

    let environment = Environment::parse(&connection.environment)
        .ok_or_else(|| unexpected("environment", &connection.environment))?;
    let opened = service
        .vault
        .open(
            &mut lock,
            CONNECTION_CREDENTIALS.of(connection_id),
            &connection.credentials_sealed,
        )
        .await;
    let credentials: Credentials = match opened {
        Ok(plain) => serde_json::from_slice(&plain).map_err(|_| ApiError::internal())?,
        // The master key was lost and with it this one: only a new key helps.
        Err(VaultError::UnknownDataKey) => {
            sqlx::query(
                "UPDATE connections SET status = 'revoked', last_error = 'key_lost'
                 WHERE user_id = $1 AND id = $2 AND key_added_at = $3",
            )
            .bind(user_id)
            .bind(connection_id)
            .bind(connection.key_added_at)
            .execute(pool)
            .await?;
            return Err(ended());
        }
        Err(error) => {
            tracing::error!("cannot open a Trading 212 key: {error}");
            return Err(ApiError::internal());
        }
    };

    let progress = Progress {
        service,
        connection_id,
    };
    let reader = Reader {
        pool,
        service,
        api: service.api(environment, credentials),
        user_id,
        connection_id,
        key_added_at: connection.key_added_at,
        account_id,
        currency,
        trigger,
        progress: &progress,
    };
    let done = if trigger == Trigger::Opened {
        reader.values_only().await
    } else {
        reader.everything().await
    };
    match done {
        Ok(problems) => {
            finish(pool, &reader, connection.consent_expires_at, &problems).await?;
            if trigger != Trigger::Opened {
                reader.thin().await?;
                crate::transfers::recompute_user(pool, user_id).await?;
            }
            lock.commit().await?;
            Ok(Synced::Done)
        }
        Err(Stop::Failed(error)) => Err(error),
        Err(Stop::Superseded | Stop::Problem(_)) => {
            tracing::info!("a Trading 212 sync stopped: its key was replaced or erased");
            Ok(Synced::Merged)
        }
    }
}

/// The connection's state after a sync. Only while it still has the key the sync
/// used: an old key that is refused says nothing about the new one.
async fn finish(
    pool: &PgPool,
    reader: &Reader<'_>,
    consent_expires_at: Option<DateTime<Utc>>,
    problems: &[Problem],
) -> Result<(), ApiError> {
    let now = Utc::now();
    let set = |changes: &str| {
        format!(
            "UPDATE connections SET {changes}
             WHERE user_id = $1 AND id = $2 AND key_added_at = $3
               AND credentials_sealed IS NOT NULL"
        )
    };
    if let Some(problem) = problems.iter().find(|p| p.failure == Failure::SessionEnded) {
        let status = sync::ended(consent_expires_at, now);
        sqlx::query(&set("status = $4, last_error = $5"))
            .bind(reader.user_id)
            .bind(reader.connection_id)
            .bind(reader.key_added_at)
            .bind(status.as_str())
            .bind(problem.code)
            .execute(pool)
            .await?;
        tracing::info!(
            "Trading 212 refused a key: the connection is {}",
            status.as_str()
        );
        return Ok(());
    }
    if reader.trigger == Trigger::Opened {
        // The next whole sync says how the connection does.
        return Ok(());
    }
    let counted = problems
        .iter()
        .find(|p| p.lasting)
        .or_else(|| problems.iter().find(|p| p.failure.counts()));
    match counted {
        // A missing permission shows at once, any other failure after a day.
        Some(problem) => {
            sqlx::query(&set(
                "failing_since = COALESCE(failing_since, $4), last_error = $5,
                 status = CASE WHEN $6 OR COALESCE(failing_since, $4)
                                         <= $4 - make_interval(hours => $7)
                               THEN 'error' ELSE status END",
            ))
            .bind(reader.user_id)
            .bind(reader.connection_id)
            .bind(reader.key_added_at)
            .bind(now)
            .bind(problem.code)
            .bind(problem.lasting)
            .bind(i32::try_from(sync::FAILING_HOURS).unwrap_or(24))
            .execute(pool)
            .await?;
        }
        None if problems.is_empty() => {
            sqlx::query(&set(
                "synced_at = $4, failing_since = NULL, last_error = NULL,
                 status = CASE WHEN status = 'error' THEN 'active' ELSE status END",
            ))
            .bind(reader.user_id)
            .bind(reader.connection_id)
            .bind(reader.key_added_at)
            .bind(now)
            .execute(pool)
            .await?;
        }
        // A rate limit that didn't end in time: neither fine nor failing.
        None => {}
    }
    Ok(())
}

/* --------------------------------------------------------------- reading */

/// What a run records.
#[derive(Default)]
struct Counts {
    received: usize,
    inserted: usize,
    known: usize,
    unread: Vec<Value>,
}

/// What a page of a history came to.
struct Stored {
    /// Rahvo had everything on it.
    all_known: bool,
    oldest: Option<NaiveDate>,
}

/// One sync of one account.
struct Reader<'a> {
    pool: &'a PgPool,
    service: &'a Trading212,
    api: Trading212Api,
    user_id: Uuid,
    connection_id: Uuid,
    /// Which key this sync uses.
    key_added_at: DateTime<Utc>,
    account_id: Uuid,
    currency: String,
    trigger: Trigger,
    progress: &'a Progress<'a>,
}

/// The day of a moment, in the server's time zone (spec 08).
fn day_of(at: DateTime<Utc>) -> NaiveDate {
    at.with_timezone(&Local).date_naive()
}

impl Reader<'_> {
    async fn values_only(&self) -> Result<Vec<Problem>, Stop> {
        let started = Utc::now();
        let problem = match self.values().await {
            Ok(_) => None,
            Err(Stop::Problem(problem)) => Some(problem),
            Err(stop) => return Err(stop),
        };
        self.write_run("value", started, &Counts::default(), None, problem)
            .await?;
        Ok(problem.into_iter().collect())
    }

    /// The values, then each history. One that fails leaves the others alone,
    /// unless the key itself is refused.
    async fn everything(&self) -> Result<Vec<Problem>, Stop> {
        let mut problems = self.values_step().await?;
        let ended =
            |problems: &[Problem]| problems.iter().any(|p| p.failure == Failure::SessionEnded);
        if ended(&problems.0) {
            return Ok(problems.0);
        }
        let started = Utc::now();
        let mut counts = Counts::default();
        let mut first_problem = None;
        for history in History::ALL {
            let part = part_of(history);
            self.progress
                .set(part, |step| step.state = api::FirstSyncState::Running);
            let state = match self.history(history, &mut counts).await {
                Ok(()) => api::FirstSyncState::Done,
                Err(Stop::Problem(problem)) => {
                    first_problem = first_problem.or(Some(problem));
                    problems.0.push(problem);
                    api::FirstSyncState::Failed
                }
                Err(stop) => return Err(stop),
            };
            self.progress.set(part, |step| step.state = state);
            if ended(&problems.0) {
                break;
            }
        }
        // Only with every movement read can the cash be checked against them.
        let off = match problems.1 {
            Some(read_at) if first_problem.is_none() => Some(self.check_cash(read_at).await?),
            _ => None,
        };
        self.write_run("history", started, &counts, off, first_problem)
            .await?;
        Ok(problems.0)
    }

    /// Reads the values as a step of a whole sync: what went wrong, and when they
    /// were read if nothing did.
    async fn values_step(&self) -> Result<(Vec<Problem>, Option<DateTime<Utc>>), Stop> {
        let part = api::FirstSyncPart::Value;
        self.progress
            .set(part, |step| step.state = api::FirstSyncState::Running);
        let started = Utc::now();
        let (problem, read_at) = match self.values().await {
            Ok(read_at) => (None, Some(read_at)),
            Err(Stop::Problem(problem)) => (Some(problem), None),
            Err(stop) => return Err(stop),
        };
        self.progress.set(part, |step| {
            step.state = match problem {
                None => api::FirstSyncState::Done,
                Some(_) => api::FirstSyncState::Failed,
            }
        });
        self.write_run("value", started, &Counts::default(), None, problem)
            .await?;
        Ok((problem.into_iter().collect(), read_at))
    }

    /// One call, tried again after a network error and once a rate limit ends.
    async fn call<T, F, Fut>(&self, mut once: F) -> Result<T, Stop>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, Error>>,
    {
        let mut waits = self.service.retry_delays.iter();
        loop {
            match patient(PATIENCE, &mut once).await {
                Ok(value) => return Ok(value),
                Err(error) => {
                    let problem = Problem::of(&error);
                    match waits.next() {
                        Some(wait) if problem.failure.retries() => {
                            tracing::info!("syncing, trying again: {error}");
                            tokio::time::sleep(*wait).await;
                        }
                        _ => {
                            tracing::warn!("syncing failed: {error}");
                            return Err(problem.into());
                        }
                    }
                }
            }
        }
    }

    /// Whether the connection still has the key this sync uses.
    async fn still_current(&self) -> Result<(), Stop> {
        let current: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM connections
                            WHERE user_id = $1 AND id = $2 AND key_added_at = $3
                              AND credentials_sealed IS NOT NULL)",
        )
        .bind(self.user_id)
        .bind(self.connection_id)
        .bind(self.key_added_at)
        .fetch_one(self.pool)
        .await?;
        if current {
            Ok(())
        } else {
            Err(Stop::Superseded)
        }
    }

    /* ----------------------------------------------------------- values */

    /// Reads and stores what the account and its holdings are worth, and says
    /// when it was read.
    async fn values(&self) -> Result<DateTime<Utc>, Stop> {
        let read_at = Utc::now();
        let summary = self.call(|| self.api.summary()).await?;
        let positions = self.call(|| self.api.positions()).await?;
        if summary.currency != self.currency {
            tracing::warn!("Trading 212 gives another currency than the account has");
            return Err(Problem::unexpected().into());
        }
        let (Some(cash), Some(invested), Some(total)) = (
            summary.cash_minor(),
            summary.invested_minor(),
            summary.total_minor(),
        ) else {
            return Err(Problem::unexpected().into());
        };

        let mut rows = PositionRows::default();
        for position in &positions {
            let instrument = &position.instrument;
            let impact = &position.wallet_impact;
            let amount = |number: &serde_json::Number| minor(&number.to_string(), &self.currency);
            let (Some(ticker), Some(value), Some(cost)) = (
                &instrument.ticker,
                amount(&impact.current_value),
                amount(&impact.total_cost),
            ) else {
                return Err(Problem::unexpected().into());
            };
            if impact
                .currency
                .as_ref()
                .is_some_and(|currency| *currency != self.currency)
            {
                return Err(Problem::unexpected().into());
            }
            rows.ticker.push(ticker.clone());
            rows.isin.push(instrument.isin.clone());
            rows.name
                .push(instrument.name.clone().unwrap_or_else(|| ticker.clone()));
            rows.quantity.push(position.quantity.to_string());
            rows.price.push(position.current_price.to_string());
            rows.instrument_currency.push(
                instrument
                    .currency
                    .clone()
                    .unwrap_or_else(|| self.currency.clone()),
            );
            rows.value.push(value);
            rows.cost.push(cost);
        }

        self.still_current().await?;
        let mut tx = self.pool.begin().await?;
        // The total is what the account holds: the other two are its parts.
        sqlx::query(
            "INSERT INTO balance_snapshots
                 (user_id, account_id, source, amount_minor, currency, reference_date, created_at,
                  balance_type, anchor)
             SELECT $1, $2, 'import', v.amount, $3, $4, $5, v.kind, v.kind = 'total'
             FROM unnest($6::text[], $7::bigint[]) AS v(kind, amount)",
        )
        .bind(self.user_id)
        .bind(self.account_id)
        .bind(&self.currency)
        .bind(day_of(read_at))
        .bind(read_at)
        .bind(["cash", "investments", "total"])
        .bind([cash, invested, total])
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO position_snapshots
                 (user_id, account_id, currency, fetched_at, ticker, isin, name, quantity, price,
                  instrument_currency, value_minor, cost_minor)
             SELECT $1, $2, $3, $4, p.ticker, p.isin, p.name, p.quantity::numeric,
                    p.price::numeric, p.instrument_currency, p.value, p.cost
             FROM unnest($5::text[], $6::text[], $7::text[], $8::text[], $9::text[], $10::text[],
                         $11::bigint[], $12::bigint[])
                  AS p(ticker, isin, name, quantity, price, instrument_currency, value, cost)
             ON CONFLICT (account_id, fetched_at, ticker) DO NOTHING",
        )
        .bind(self.user_id)
        .bind(self.account_id)
        .bind(&self.currency)
        .bind(read_at)
        .bind(&rows.ticker)
        .bind(&rows.isin)
        .bind(&rows.name)
        .bind(&rows.quantity)
        .bind(&rows.price)
        .bind(&rows.instrument_currency)
        .bind(&rows.value)
        .bind(&rows.cost)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(read_at)
    }

    /// Compares the cash read at `read_at` with the last cash that matched and
    /// what moved since: what Trading 212 reports minus what Rahvo adds up. The
    /// first one has nothing to be compared with, and starts the check.
    ///
    /// A movement counts by its own time. One that is older than the last match
    /// but came after it was not in that match, so it counts too.
    async fn check_cash(&self, read_at: DateTime<Utc>) -> Result<i64, Stop> {
        let mut tx = self.pool.begin().await?;
        let derived: Option<i64> = sqlx::query_scalar(
            "SELECT (b.amount_minor
                 + COALESCE((SELECT sum(t.amount_minor) FROM transactions t
                             WHERE t.user_id = b.user_id AND t.account_id = b.account_id
                               AND t.source = 'import'
                               AND (t.raw ->> 'at')::timestamptz <= $3
                               AND ((t.raw ->> 'at')::timestamptz > b.created_at
                                    OR t.created_at > b.checked_at)), 0)
                 + COALESCE((SELECT sum(f.net_value_minor) FROM investment_fills f
                             WHERE f.user_id = b.user_id AND f.account_id = b.account_id
                               -- A corporate action changes quantities, not cash.
                               AND f.kind = 'TRADE'
                               AND f.filled_at <= $3
                               AND (f.filled_at > b.created_at
                                    OR f.created_at > b.checked_at)), 0))::bigint
             FROM balance_snapshots b
             WHERE b.user_id = $1 AND b.account_id = $2 AND b.balance_type = 'cash'
               AND b.off_minor = 0 AND b.checked_at IS NOT NULL
             ORDER BY b.created_at DESC LIMIT 1",
        )
        .bind(self.user_id)
        .bind(self.account_id)
        .bind(read_at)
        .fetch_optional(&mut *tx)
        .await?;
        let off: i64 = sqlx::query_scalar(
            "UPDATE balance_snapshots
             SET off_minor = amount_minor - COALESCE($4, amount_minor), checked_at = now()
             WHERE user_id = $1 AND account_id = $2 AND balance_type = 'cash' AND created_at = $3
             RETURNING off_minor",
        )
        .bind(self.user_id)
        .bind(self.account_id)
        .bind(read_at)
        .bind(derived)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(off)
    }

    /* ---------------------------------------------------------- history */

    /// Reads a history page by page, from its newest item: to its end the first
    /// time, and later until what Rahvo has.
    async fn history(&self, history: History, counts: &mut Counts) -> Result<(), Stop> {
        let read_before: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM investment_histories
                            WHERE user_id = $1 AND account_id = $2 AND history = $3)",
        )
        .bind(self.user_id)
        .bind(self.account_id)
        .bind(history.as_str())
        .fetch_one(self.pool)
        .await?;
        let newest_known = if read_before {
            self.newest(history).await?
        } else {
            None
        };

        let mut query: Option<String> = None;
        let mut asked: HashSet<String> = HashSet::new();
        for pages in 1..=MOST_PAGES {
            let (page, rest) = self
                .call(|| self.api.history(history, query.as_deref()))
                .await?;
            self.still_current().await?;
            let stored = self.store(history, page.items, counts).await?;
            self.progress.set(part_of(history), |step| {
                step.pages = pages;
                step.back_to = stored.oldest.or(step.back_to);
            });
            let Some(next) = page.next else {
                return self.read_to_the_end(history).await;
            };
            if stored
                .oldest
                .is_some_and(|oldest| read_enough(stored.all_known, oldest, newest_known))
            {
                return Ok(());
            }
            // The same page again would never end.
            if !asked.insert(next.clone()) {
                break;
            }
            query = Some(next);
            tokio::time::sleep(rest).await;
        }
        tracing::warn!("a Trading 212 history has no end");
        Err(Problem::unexpected().into())
    }

    /// The newest item stored from a history.
    async fn newest(&self, history: History) -> Result<Option<NaiveDate>, sqlx::Error> {
        let prefix = match history {
            History::Orders => {
                let newest: Option<DateTime<Utc>> = sqlx::query_scalar(
                    "SELECT max(filled_at) FROM investment_fills
                     WHERE user_id = $1 AND account_id = $2",
                )
                .bind(self.user_id)
                .bind(self.account_id)
                .fetch_one(self.pool)
                .await?;
                return Ok(newest.map(day_of));
            }
            History::Transactions => "tx:",
            History::Dividends => "div:",
        };
        sqlx::query_scalar(
            "SELECT max(booked_on) FROM transactions
             WHERE user_id = $1 AND account_id = $2 AND starts_with(provider_tx_id, $3)",
        )
        .bind(self.user_id)
        .bind(self.account_id)
        .bind(prefix)
        .fetch_one(self.pool)
        .await
    }

    async fn read_to_the_end(&self, history: History) -> Result<(), Stop> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO investment_histories (user_id, account_id, history) VALUES ($1, $2, $3)
             ON CONFLICT DO NOTHING",
        )
        .bind(self.user_id)
        .bind(self.account_id)
        .bind(history.as_str())
        .execute(&mut *tx)
        .await?;
        if history == History::Transactions {
            sqlx::query(
                "UPDATE accounts SET history_start = COALESCE(
                     (SELECT min(booked_on) FROM transactions
                      WHERE user_id = $1 AND account_id = $2 AND source = 'import'), $3)
                 WHERE user_id = $1 AND id = $2 AND history_start IS NULL",
            )
            .bind(self.user_id)
            .bind(self.account_id)
            .bind(day_of(Utc::now()))
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Stores a page, insert only. An item that can't be read is kept as it came,
    /// in the run.
    async fn store(
        &self,
        history: History,
        items: Vec<Value>,
        counts: &mut Counts,
    ) -> Result<Stored, Stop> {
        counts.received += items.len();
        let (sent, inserted, oldest) = match history {
            History::Transactions | History::Dividends => {
                let mut rows = MovementRows::default();
                for item in items {
                    let read = match history {
                        History::Dividends => read_dividend(&item, &self.currency),
                        _ => read_movement(&item, &self.currency),
                    };
                    match read {
                        Some(read) => rows.push(history, read, &item),
                        None => counts.unread.push(item),
                    }
                }
                let oldest = rows.booked_on.iter().min().copied();
                (rows.id.len(), self.insert_movements(rows).await?, oldest)
            }
            History::Orders => {
                let mut rows = FillRows::default();
                let mut oldest: Option<NaiveDate> = None;
                for item in items {
                    let (day, read) = read_order(&item, &self.currency);
                    oldest = oldest.into_iter().chain(day).min();
                    match read {
                        Ok(Some(fill)) => rows.push(fill, &item),
                        // Cancelled or refused: nothing happened.
                        Ok(None) => counts.received -= 1,
                        Err(()) => counts.unread.push(item),
                    }
                }
                (rows.id.len(), self.insert_fills(rows).await?, oldest)
            }
        };
        counts.inserted += inserted;
        counts.known += sent - inserted;
        Ok(Stored {
            all_known: inserted == 0,
            oldest,
        })
    }

    async fn insert_movements(&self, rows: MovementRows) -> Result<usize, sqlx::Error> {
        let done = sqlx::query(
            "INSERT INTO transactions
                 (user_id, account_id, currency, source, provider_tx_id, booked_on, amount_minor,
                  description, raw)
             SELECT $1, $2, $3, 'import', r.id, r.booked_on, r.amount, r.description, r.raw::jsonb
             FROM unnest($4::text[], $5::date[], $6::bigint[], $7::text[], $8::text[])
                  AS r(id, booked_on, amount, description, raw)
             ON CONFLICT (account_id, provider_tx_id) DO NOTHING",
        )
        .bind(self.user_id)
        .bind(self.account_id)
        .bind(&self.currency)
        .bind(rows.id)
        .bind(rows.booked_on)
        .bind(rows.amount)
        .bind(rows.description)
        .bind(rows.raw)
        .execute(self.pool)
        .await?;
        Ok(usize::try_from(done.rows_affected()).unwrap_or(usize::MAX))
    }

    async fn insert_fills(&self, rows: FillRows) -> Result<usize, sqlx::Error> {
        let done = sqlx::query(
            "INSERT INTO investment_fills
                 (user_id, account_id, currency, provider_fill_id, provider_order_id, kind, ticker,
                  isin, name, side, quantity, price, instrument_currency, net_value_minor, fx_rate,
                  taxes, filled_at, raw)
             SELECT $1, $2, $3, r.id, r.order_id, r.kind, r.ticker, r.isin, r.name, r.side,
                    r.quantity::numeric, r.price::numeric, r.instrument_currency, r.net_value,
                    r.fx_rate::numeric, r.taxes::jsonb, r.filled_at, r.raw::jsonb
             FROM unnest($4::text[], $5::text[], $6::text[], $7::text[], $8::text[], $9::text[],
                         $10::text[], $11::text[], $12::text[], $13::text[], $14::bigint[],
                         $15::text[], $16::text[], $17::timestamptz[], $18::text[])
                  AS r(id, order_id, kind, ticker, isin, name, side, quantity, price,
                       instrument_currency, net_value, fx_rate, taxes, filled_at, raw)
             ON CONFLICT (account_id, provider_fill_id) DO NOTHING",
        )
        .bind(self.user_id)
        .bind(self.account_id)
        .bind(&self.currency)
        .bind(rows.id)
        .bind(rows.order_id)
        .bind(rows.kind)
        .bind(rows.ticker)
        .bind(rows.isin)
        .bind(rows.name)
        .bind(rows.side)
        .bind(rows.quantity)
        .bind(rows.price)
        .bind(rows.instrument_currency)
        .bind(rows.net_value)
        .bind(rows.fx_rate)
        .bind(rows.taxes)
        .bind(rows.filled_at)
        .bind(rows.raw)
        .execute(self.pool)
        .await?;
        Ok(usize::try_from(done.rows_affected()).unwrap_or(usize::MAX))
    }

    /* ---------------------------------------------------------- the runs */

    async fn write_run(
        &self,
        job: &str,
        started: DateTime<Utc>,
        counts: &Counts,
        off: Option<i64>,
        problem: Option<Problem>,
    ) -> Result<(), sqlx::Error> {
        let number = |value: usize| i32::try_from(value).unwrap_or(i32::MAX);
        sqlx::query(
            "INSERT INTO sync_runs
                 (user_id, connection_id, account_id, job, trigger, started_at, received, inserted,
                  known, balance_off_minor, error, unread)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12::jsonb)",
        )
        .bind(self.user_id)
        .bind(self.connection_id)
        .bind(self.account_id)
        .bind(job)
        .bind(self.trigger.as_str())
        .bind(started)
        .bind(number(counts.received))
        .bind(number(counts.inserted))
        .bind(number(counts.known))
        .bind(off)
        .bind(problem.map(|problem| problem.code))
        .bind(Value::Array(counts.unread.clone()).to_string())
        .execute(self.pool)
        .await?;
        Ok(())
    }

    /// Keeps every reading of the values for 90 days, then the last one of each
    /// day; and the runs for 90 days.
    async fn thin(&self) -> Result<(), ApiError> {
        let mut tx = self.pool.begin().await?;
        let before = Utc::now() - chrono::Days::new(EVERY_VALUE_DAYS);
        // The readings to keep, by the total each one has.
        for (table, time, only) in [
            ("position_snapshots", "fetched_at", ""),
            (
                "balance_snapshots",
                "created_at",
                "AND source = 'import' AND balance_type IN ('cash', 'investments', 'total')",
            ),
        ] {
            // The names are constants of this program, never input.
            sqlx::query(&format!(
                "DELETE FROM {table} WHERE user_id = $1 AND account_id = $2 AND {time} < $3 {only}
                   AND {time} NOT IN (
                       SELECT max(created_at) FROM balance_snapshots
                       WHERE user_id = $1 AND account_id = $2 AND balance_type = 'total'
                       GROUP BY reference_date)"
            ))
            .bind(self.user_id)
            .bind(self.account_id)
            .bind(before)
            .execute(&mut *tx)
            .await?;
        }
        old_runs(&mut tx, self.user_id).await?;
        tx.commit().await?;
        Ok(())
    }
}

async fn old_runs(db: &mut PgConnection, user_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM sync_runs WHERE user_id = $1 AND finished_at < now() - make_interval(days => $2)",
    )
    .bind(user_id)
    .bind(i32::try_from(sync::RUNS_KEPT_DAYS).unwrap_or(i32::MAX))
    .execute(db)
    .await?;
    Ok(())
}

/* ---------------------------------------------------- items, as stored */

/// Columns to insert many rows at once with `unnest`.
#[derive(Default)]
struct PositionRows {
    ticker: Vec<String>,
    isin: Vec<Option<String>>,
    name: Vec<String>,
    quantity: Vec<String>,
    price: Vec<String>,
    instrument_currency: Vec<String>,
    value: Vec<i64>,
    cost: Vec<i64>,
}

/// A cash movement as Rahvo stores it.
#[derive(Debug, PartialEq, Eq)]
struct ReadMovement {
    id: String,
    at: DateTime<Utc>,
    amount_minor: i64,
    description: String,
}

#[derive(Default)]
struct MovementRows {
    id: Vec<String>,
    booked_on: Vec<NaiveDate>,
    amount: Vec<i64>,
    description: Vec<String>,
    raw: Vec<String>,
}

impl MovementRows {
    fn push(&mut self, history: History, read: ReadMovement, item: &Value) {
        self.id.push(read.id);
        self.booked_on.push(day_of(read.at));
        self.amount.push(read.amount_minor);
        self.description.push(read.description);
        self.raw.push(
            json!({ "history": history.as_str(), "at": read.at.to_rfc3339(), "item": item })
                .to_string(),
        );
    }
}

/// An item's id at Trading 212, when it has one.
fn reference(prefix: &str, reference: &str) -> Option<String> {
    let reference = reference.trim();
    (!reference.is_empty()).then(|| format!("{prefix}:{reference}"))
}

fn in_range(at: DateTime<Utc>) -> Option<DateTime<Utc>> {
    record::date(day_of(at)).ok().map(|_| at)
}

fn read_movement(item: &Value, currency: &str) -> Option<ReadMovement> {
    let read: CashMovement = serde::Deserialize::deserialize(item).ok()?;
    let kind = Movement::parse(&read.kind)?;
    // Rahvo doesn't guess a rate: the item is kept as it came.
    if read.currency != currency {
        return None;
    }
    Some(ReadMovement {
        id: reference("tx", &read.reference)?,
        at: in_range(read.date_time)?,
        amount_minor: kind.signed(minor(&read.amount.to_string(), currency)?),
        description: kind.description().to_owned(),
    })
}

fn read_dividend(item: &Value, currency: &str) -> Option<ReadMovement> {
    let read: Dividend = serde::Deserialize::deserialize(item).ok()?;
    if read.currency != currency {
        return None;
    }
    let name = read
        .instrument
        .and_then(|instrument| instrument.name)
        .or(read.ticker)
        .unwrap_or_else(|| super::INSTITUTION.to_owned());
    Some(ReadMovement {
        id: reference("div", &read.reference)?,
        at: in_range(read.paid_on)?,
        amount_minor: minor(&read.amount.to_string(), currency)?,
        description: dividend_description(&name, read.kind.as_deref().unwrap_or_default()),
    })
}

/// A fill as Rahvo stores it.
struct ReadFill {
    id: String,
    order_id: String,
    kind: String,
    ticker: String,
    isin: Option<String>,
    name: Option<String>,
    side: Side,
    quantity: String,
    price: String,
    instrument_currency: Option<String>,
    net_value_minor: i64,
    fx_rate: Option<String>,
    taxes: Value,
    filled_at: DateTime<Utc>,
}

#[derive(Default)]
struct FillRows {
    id: Vec<String>,
    order_id: Vec<String>,
    kind: Vec<String>,
    ticker: Vec<String>,
    isin: Vec<Option<String>>,
    name: Vec<Option<String>>,
    side: Vec<&'static str>,
    quantity: Vec<String>,
    price: Vec<String>,
    instrument_currency: Vec<Option<String>>,
    net_value: Vec<i64>,
    fx_rate: Vec<Option<String>>,
    taxes: Vec<String>,
    filled_at: Vec<DateTime<Utc>>,
    raw: Vec<String>,
}

impl FillRows {
    fn push(&mut self, fill: ReadFill, item: &Value) {
        self.id.push(fill.id);
        self.order_id.push(fill.order_id);
        self.kind.push(fill.kind);
        self.ticker.push(fill.ticker);
        self.isin.push(fill.isin);
        self.name.push(fill.name);
        self.side.push(fill.side.as_str());
        self.quantity.push(fill.quantity);
        self.price.push(fill.price);
        self.instrument_currency.push(fill.instrument_currency);
        self.net_value.push(fill.net_value_minor);
        self.fx_rate.push(fill.fx_rate);
        self.taxes.push(fill.taxes.to_string());
        self.filled_at.push(fill.filled_at);
        self.raw.push(item.to_string());
    }
}

/// The day of an order, and its fill: none when it never filled, an error when it
/// can't be read.
#[allow(clippy::type_complexity)]
fn read_order(item: &Value, currency: &str) -> (Option<NaiveDate>, Result<Option<ReadFill>, ()>) {
    let Ok(read) = <HistoricalOrder as serde::Deserialize>::deserialize(item) else {
        return (None, Err(()));
    };
    let HistoricalOrder { order, fill } = read;
    let created = order.created_at.map(day_of);
    let Some(fill) = fill else {
        return (created, Ok(None));
    };
    let day = Some(day_of(fill.filled_at));
    let (instrument_currency, isin, name) = order
        .instrument
        .map_or((None, None, None), |i| (i.currency, i.isin, i.name));
    let read = || {
        if fill.wallet_impact.currency != currency {
            return None;
        }
        let side = Side::parse(order.side.as_deref()?)?;
        Some(ReadFill {
            id: fill.id.to_string(),
            order_id: order.id.to_string(),
            kind: fill.kind.unwrap_or_else(|| "TRADE".to_owned()),
            ticker: order.ticker,
            isin,
            name,
            side,
            // The side says which way it went.
            quantity: fill.quantity.to_string().trim_start_matches('-').to_owned(),
            price: fill.price.to_string(),
            instrument_currency,
            net_value_minor: side
                .signed(minor(&fill.wallet_impact.net_value.to_string(), currency)?),
            fx_rate: fill.wallet_impact.fx_rate.map(|rate| rate.to_string()),
            taxes: fill
                .wallet_impact
                .taxes
                .filter(Value::is_array)
                .unwrap_or_else(|| json!([])),
            filled_at: in_range(fill.filled_at)?,
        })
    };
    (day, read().map(Some).ok_or(()))
}
