//! Syncing connected banks (spec 02, "Sync", "Multi-currency" and "Errors and
//! limits"): balances and transactions come in, insert only, and each sync of
//! an account leaves a run that says what happened.
//!
//! | Route | What |
//! |---|---|
//! | `POST /api/connections/{id}/sync` | syncs a connection now: at most every 15 minutes |
//! | `GET /api/connections/{id}/runs` | its last syncs, newest first |
//!
//! A connection also syncs right after it is made or renewed ([`signed_in`]) and four times a
//! day on its own ([`schedule`]). One sync of a connection runs at a time (a
//! Postgres lock), and each account commits on its own, so a sync that stops
//! half-way keeps what it imported and a new one is always safe.

use std::{net::IpAddr, sync::Arc, time::Duration};

use api_types::bank as api;
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use rahvo_domain::{
    bank::Status,
    sync::{self, Failure, Fields, TxId, Window},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    edenred,
    enable_banking::{
        self, AccountUid, Balance, Direction, EnableBanking, ErrorKind, FetchedTransaction, Psu,
        TransactionQuery, TransactionStatus,
    },
    json::PathParam,
    month::load::unexpected,
    open_banking::OpenBanking,
    trading212,
    vault::ACCOUNT_UID,
};

/// How many runs `GET /api/connections/{id}/runs` gives.
const RUNS_SHOWN: i64 = 30;
/// How often the scheduler looks for connections that are due.
const SCHEDULER_EVERY: Duration = Duration::from_secs(60);

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/connections/{id}/sync", post(sync_now))
        .route("/api/connections/{id}/runs", get(runs))
}

/// What started a sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Scheduled,
    OnDemand,
    /// Right after the connection was made.
    First,
    /// Right after a connection was renewed.
    Renewal,
}

impl Trigger {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Scheduled => "scheduled",
            Self::OnDemand => "on_demand",
            Self::First => "first",
            Self::Renewal => "renewal",
        }
    }
}

/// How a sync went, as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Synced {
    /// It ran.
    Done,
    /// Another one of the same connection was running: this one waited for it,
    /// or, if scheduled, left it alone.
    Merged,
}

/* --------------------------------------------------------------- routes */

/// What reads a connection.
enum Source {
    Bank(Arc<OpenBanking>),
    Trading212(Arc<trading212::Trading212>),
    Edenred(Arc<edenred::Edenred>),
}

async fn sync_now(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Vec<api::SyncRun>>, ApiError> {
    let now = Utc::now();
    let found: Option<(String, String, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT provider, status, on_demand_at FROM connections
         WHERE user_id = $1 AND id = $2
           AND (provider <> 'trading212' OR credentials_sealed IS NOT NULL)
           AND (provider <> 'edenred' OR removed_at IS NULL)",
    )
    .bind(user.id)
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;
    let (provider, status, last) = found.ok_or_else(no_connection)?;
    // What the server needs for it, before the click counts.
    let source = if provider == "trading212" {
        Source::Trading212(trading212::service(&state)?.clone())
    } else if provider == "edenred" {
        if Status::parse(&status).is_some_and(Status::is_over) {
            return Err(edenred::sync::sign_in_again());
        }
        Source::Edenred(edenred::service(&state)?.clone())
    } else {
        Source::Bank(state.open_banking.clone().ok_or_else(|| {
            ApiError::conflict(
                "open_banking_off",
                "This server has no open banking credentials: banks can't be synced",
            )
        })?)
    };
    if let Some(next) = sync::on_demand_wait(last, now) {
        let minutes = (next - now).num_minutes() + 1;
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "sync_too_soon",
            format!("A connection syncs at most every 15 minutes: try again in {minutes} min"),
        ));
    }
    sqlx::query("UPDATE connections SET on_demand_at = $3 WHERE user_id = $1 AND id = $2")
        .bind(user.id)
        .bind(id)
        .bind(now)
        .execute(&state.pool)
        .await?;
    match source {
        Source::Bank(open) => {
            let psu = Some(psu(&headers));
            run(&state.pool, &open, user.id, id, Trigger::OnDemand, psu).await?;
        }
        Source::Trading212(service) => {
            let trigger = trading212::sync::Trigger::OnDemand;
            trading212::sync::run(&state.pool, &service, user.id, id, trigger).await?;
        }
        Source::Edenred(service) => {
            edenred::sync::run(&state.pool, &service, user.id, id, Trigger::OnDemand).await?;
        }
    }
    let mut db = state.pool.acquire().await?;
    Ok(Json(list_runs(&mut db, user.id, id).await?))
}

/// The person at the screen: the first address a proxy forwarded, and their
/// browser.
pub(crate) fn psu(headers: &HeaderMap) -> Psu {
    let text = |name| headers.get(name).and_then(|value| value.to_str().ok());
    let ip_address = text("x-forwarded-for")
        .and_then(|list| list.split(',').next())
        .or_else(|| text("x-real-ip"))
        .and_then(|ip| ip.trim().parse::<IpAddr>().ok());
    Psu {
        ip_address,
        user_agent: text(header::USER_AGENT.as_str()).map(str::to_owned),
    }
}

async fn runs(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<Json<Vec<api::SyncRun>>, ApiError> {
    let mut db = state.pool.acquire().await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM connections WHERE user_id = $1 AND id = $2)",
    )
    .bind(user.id)
    .bind(id)
    .fetch_one(&mut *db)
    .await?;
    if !exists {
        return Err(no_connection());
    }
    Ok(Json(list_runs(&mut db, user.id, id).await?))
}

pub(crate) fn no_connection() -> ApiError {
    ApiError::not_found("No such connection")
}

#[derive(sqlx::FromRow)]
struct RunRow {
    id: Uuid,
    account_id: Option<Uuid>,
    job: String,
    trigger: String,
    date_from: Option<NaiveDate>,
    date_to: Option<NaiveDate>,
    started_at: DateTime<Utc>,
    finished_at: DateTime<Utc>,
    received: i32,
    inserted: i32,
    known: i32,
    pending: i32,
    balance_off_minor: Option<i64>,
    error: Option<String>,
    unread: i32,
}

async fn list_runs(
    db: &mut PgConnection,
    user_id: Uuid,
    connection_id: Uuid,
) -> Result<Vec<api::SyncRun>, ApiError> {
    let rows: Vec<RunRow> = sqlx::query_as(
        "SELECT id, account_id, job, trigger, date_from, date_to, started_at, finished_at, received,
                inserted, known, pending, balance_off_minor, error,
                jsonb_array_length(unread) AS unread
         FROM sync_runs WHERE user_id = $1 AND connection_id = $2
         ORDER BY finished_at DESC, id LIMIT $3",
    )
    .bind(user_id)
    .bind(connection_id)
    .bind(RUNS_SHOWN)
    .fetch_all(db)
    .await?;
    let count = |value: i32| u32::try_from(value).unwrap_or(0);
    rows.into_iter()
        .map(|row| {
            Ok(api::SyncRun {
                id: row.id,
                account_id: row.account_id,
                job: match row.job.as_str() {
                    "history" => api::SyncJob::History,
                    "value" => api::SyncJob::Value,
                    other => return Err(unexpected("sync job", other)),
                },
                trigger: match row.trigger.as_str() {
                    "scheduled" => api::SyncTrigger::Scheduled,
                    "on_demand" => api::SyncTrigger::OnDemand,
                    "first" => api::SyncTrigger::First,
                    "renewal" => api::SyncTrigger::Renewal,
                    "opened" => api::SyncTrigger::Opened,
                    other => return Err(unexpected("sync trigger", other)),
                },
                date_from: row.date_from,
                date_to: row.date_to,
                started_at: row.started_at,
                finished_at: row.finished_at,
                received: count(row.received),
                inserted: count(row.inserted),
                known: count(row.known),
                pending: count(row.pending),
                unread: count(row.unread),
                balance_off_minor: row.balance_off_minor,
                error: row.error,
            })
        })
        .collect()
}

/* ------------------------------------------------------------ triggers */

/// The sync right after the person signed in at the bank, in the background: a
/// new connection's first, or the catch-up of a renewed one. Many banks give
/// long history only within minutes of the sign-in, and only while the person
/// is there: `psu` is them. Without their address the call says nobody is, as
/// banks that want it refuse a call with only the rest.
pub(crate) fn signed_in(
    pool: PgPool,
    open: Arc<OpenBanking>,
    user_id: Uuid,
    connection_id: Uuid,
    trigger: Trigger,
    psu: Psu,
) {
    let psu = Some(psu).filter(|psu| psu.ip_address.is_some());
    let task = open.clone();
    open.spawn(async move {
        if let Err(error) = run(&pool, &task, user_id, connection_id, trigger, psu).await {
            tracing::warn!("the sync after signing in failed: {}", error.code());
        }
    });
}

/// Syncs every connection whose scheduled slot came, once a minute, for as long
/// as the server runs.
pub fn schedule(pool: PgPool, open: Arc<OpenBanking>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(SCHEDULER_EVERY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            if let Err(error) = scheduled(&pool, &open).await {
                tracing::warn!("scheduled syncs: {error}");
            }
        }
    });
}

/// Syncs, one after the other, the connections that are due now.
pub async fn scheduled(pool: &PgPool, open: &OpenBanking) -> Result<usize, sqlx::Error> {
    let now = Utc::now();
    let candidates: Vec<(Uuid, Uuid, Option<DateTime<Utc>>, i32)> = sqlx::query_as(
        "SELECT user_id, id, scheduled_at, sync_offset FROM connections
         WHERE session_sealed IS NOT NULL AND status NOT IN ('expired', 'revoked')
           AND consent_expires_at > $1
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
        if let Err(error) = run(pool, open, user_id, id, Trigger::Scheduled, None).await {
            tracing::warn!("a scheduled sync failed: {}", error.code());
        }
    }
    Ok(count)
}

/* ----------------------------------------------------------------- sync */

/// An account of the connection being synced.
struct Target {
    id: Uuid,
    /// The bank account's identity (spec 02): what a transaction without an
    /// id is hashed with, so its id survives a merge and a new connection.
    identity: String,
    currency: String,
    /// A credit card: only some balances say what is owed.
    is_card: bool,
    history_start: Option<NaiveDate>,
    last_booked: Option<NaiveDate>,
    paused_until: Option<DateTime<Utc>>,
    /// When its last sync ended well.
    synced_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct TargetRow {
    id: Uuid,
    provider_account_id: String,
    currency: String,
    is_card: bool,
    uid_sealed: Vec<u8>,
    history_start: Option<NaiveDate>,
    last_booked: Option<NaiveDate>,
    paused_until: Option<DateTime<Utc>>,
    /// When its last sync ended well.
    synced_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct ConnectionRow {
    status: String,
    consent_expires_at: DateTime<Utc>,
    has_session: bool,
    sync_offset: i32,
}

/// What a sync of an account found wrong, for its run and the connection.
struct Problem {
    failure: Failure,
    /// Stable, for the app to say in the person's language.
    code: &'static str,
}

impl Problem {
    fn of(failure: Failure) -> Self {
        let code = match failure {
            Failure::Network => "network",
            Failure::Unavailable => "bank_unavailable",
            Failure::RateLimited => "rate_limited",
            Failure::SessionEnded => "session_ended",
            Failure::Period => "wrong_period",
            Failure::Other => "bank_refused",
        };
        Self { failure, code }
    }
}

fn failure(error: &enable_banking::Error) -> Failure {
    match error.kind {
        ErrorKind::Unavailable if error.status == Some(503) => Failure::Unavailable,
        ErrorKind::Unavailable => Failure::Network,
        ErrorKind::RateLimited => Failure::RateLimited,
        ErrorKind::SessionEnded | ErrorKind::Unauthorized => Failure::SessionEnded,
        ErrorKind::WrongPeriod => Failure::Period,
        ErrorKind::Refused | ErrorKind::Unexpected => Failure::Other,
    }
}

/// The lock that lets one sync of a connection run at a time: its id's first
/// eight bytes.
pub(crate) fn lock_key(connection_id: Uuid) -> i64 {
    let bytes = connection_id.as_bytes();
    i64::from_be_bytes(bytes[..8].try_into().expect("a uuid has 16 bytes"))
}

/// Syncs every account of a connection. `psu` is the person who asked for it,
/// if one did.
pub async fn run(
    pool: &PgPool,
    open: &OpenBanking,
    user_id: Uuid,
    connection_id: Uuid,
    trigger: Trigger,
    psu: Option<Psu>,
) -> Result<Synced, ApiError> {
    // Held until this sync ends: the transaction rolls back when dropped, which
    // also lets go of the lock if anything fails.
    let mut lock = pool.begin().await?;
    let locked: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1)")
        .bind(lock_key(connection_id))
        .fetch_one(&mut *lock)
        .await?;
    if !locked {
        drop(lock);
        if trigger != Trigger::Scheduled {
            // Wait for the one running: its result is this one's.
            let mut wait = pool.begin().await?;
            sqlx::query("SELECT pg_advisory_xact_lock($1)")
                .bind(lock_key(connection_id))
                .execute(&mut *wait)
                .await?;
        }
        return Ok(Synced::Merged);
    }

    let now = Utc::now();
    let connection: ConnectionRow = sqlx::query_as(
        "SELECT status, consent_expires_at, session_sealed IS NOT NULL AS has_session, sync_offset
         FROM connections WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(connection_id)
    .fetch_optional(&mut *lock)
    .await?
    .ok_or_else(no_connection)?;
    let status = Status::parse(&connection.status)
        .ok_or_else(|| unexpected("status", &connection.status))?
        .at(Some(connection.consent_expires_at), now);
    if !connection.has_session || status.is_over() {
        return Err(ApiError::conflict(
            "connection_ended",
            "The access to this bank ended: renew it to sync",
        ));
    }
    if trigger != Trigger::OnDemand {
        sqlx::query("UPDATE connections SET scheduled_at = $3 WHERE user_id = $1 AND id = $2")
            .bind(user_id)
            .bind(connection_id)
            .bind(now)
            .execute(pool)
            .await?;
    }

    let rows: Vec<TargetRow> = sqlx::query_as(
        "SELECT a.id, a.provider_account_id, a.currency, a.kind = 'credit_card' AS is_card,
                a.uid_sealed, a.history_start, a.paused_until, a.synced_at,
                (SELECT max(t.booked_on) FROM transactions t
                 WHERE t.account_id = a.id AND t.user_id = a.user_id AND t.source = 'import')
                    AS last_booked
         FROM accounts a
         WHERE a.user_id = $1 AND a.connection_id = $2 AND a.uid_sealed IS NOT NULL
               AND a.provider_account_id IS NOT NULL
         ORDER BY a.created_at, a.id",
    )
    .bind(user_id)
    .bind(connection_id)
    .fetch_all(&mut *lock)
    .await?;
    // A multi-currency account is one Rahvo account per currency, all with the
    // same uid: it is asked for once.
    let mut groups: Vec<(AccountUid, Vec<Target>)> = Vec::new();
    for row in rows {
        let uid = open
            .vault
            .open(&mut lock, ACCOUNT_UID.of(row.id), &row.uid_sealed)
            .await
            .map_err(|error| {
                tracing::error!("cannot open an account's bank id: {error}");
                ApiError::internal()
            })?;
        let uid = AccountUid::new(String::from_utf8(uid).map_err(|_| ApiError::internal())?);
        let target = Target {
            id: row.id,
            identity: row.provider_account_id,
            currency: row.currency,
            is_card: row.is_card,
            history_start: row.history_start,
            last_booked: row.last_booked,
            paused_until: row.paused_until,
            synced_at: row.synced_at,
        };
        match groups.iter_mut().find(|(known, _)| *known == uid) {
            Some((_, targets)) => targets.push(target),
            None => groups.push((uid, vec![target])),
        }
    }

    let api = match psu {
        Some(psu) => open.api.attended(psu),
        None => open.api.clone(),
    };
    let context = Context {
        pool,
        api: &api,
        delays: &open.retry_delays,
        user_id,
        connection_id,
        trigger,
        offset: i64::from(connection.sync_offset),
    };
    let mut problems: Vec<Problem> = Vec::new();
    for (uid, targets) in &groups {
        let problem = context.group(uid, targets).await?;
        let ended = problem
            .as_ref()
            .is_some_and(|p| p.failure == Failure::SessionEnded);
        problems.extend(problem);
        if ended {
            break;
        }
    }

    finish(pool, user_id, connection_id, &connection, &problems).await?;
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

/// The connection's state after a sync: ended, failing, failing for a day, or
/// fine again.
async fn finish(
    pool: &PgPool,
    user_id: Uuid,
    connection_id: Uuid,
    connection: &ConnectionRow,
    problems: &[Problem],
) -> Result<(), ApiError> {
    let now = Utc::now();
    if problems.iter().any(|p| p.failure == Failure::SessionEnded) {
        let status = sync::ended(Some(connection.consent_expires_at), now);
        sqlx::query(
            "UPDATE connections SET status = $3, last_error = 'session_ended', ended_at = $4
             WHERE user_id = $1 AND id = $2",
        )
        .bind(user_id)
        .bind(connection_id)
        .bind(status.as_str())
        .bind(now)
        .execute(pool)
        .await?;
        tracing::info!(
            "a bank session ended: the connection is {}",
            status.as_str()
        );
        return Ok(());
    }
    match problems.iter().find(|p| p.failure.counts()) {
        Some(problem) => {
            let since: DateTime<Utc> = sqlx::query_scalar(
                "UPDATE connections SET failing_since = COALESCE(failing_since, $3),
                                        last_error = $4
                 WHERE user_id = $1 AND id = $2 RETURNING failing_since",
            )
            .bind(user_id)
            .bind(connection_id)
            .bind(now)
            .bind(problem.code)
            .fetch_one(pool)
            .await?;
            if sync::failing_too_long(since, now) {
                sqlx::query(
                    "UPDATE connections SET status = 'error' WHERE user_id = $1 AND id = $2",
                )
                .bind(user_id)
                .bind(connection_id)
                .execute(pool)
                .await?;
            }
        }
        None if problems.is_empty() => {
            sqlx::query(
                "UPDATE connections
                 SET synced_at = $3, failing_since = NULL, last_error = NULL,
                     status = CASE WHEN status = 'error' THEN 'active' ELSE status END
                 WHERE user_id = $1 AND id = $2",
            )
            .bind(user_id)
            .bind(connection_id)
            .bind(now)
            .execute(pool)
            .await?;
        }
        // A rate limit or a bank under maintenance: neither fine nor failing.
        None => {}
    }
    Ok(())
}

/// What every account of one sync shares.
struct Context<'a> {
    pool: &'a PgPool,
    api: &'a EnableBanking,
    delays: &'a [Duration],
    user_id: Uuid,
    connection_id: Uuid,
    trigger: Trigger,
    offset: i64,
}

/// What one account's run records.
#[derive(Default)]
struct Counts {
    received: usize,
    inserted: usize,
    known: usize,
    pending: usize,
    balance_off_minor: Option<i64>,
    unread: Vec<Value>,
}

/// A transaction as Rahvo stores it.
struct Read {
    booked: bool,
    booked_on: NaiveDate,
    value_on: Option<NaiveDate>,
    amount_minor: i64,
    currency: String,
    description: String,
    counterparty_name: Option<String>,
    counterparty_iban: Option<String>,
    entry_reference: Option<String>,
    transaction_id: Option<String>,
    raw: Value,
}

impl Context<'_> {
    /// One call, tried again after a network error or a bank under maintenance.
    async fn call<T, F, Fut>(&self, mut once: F) -> Result<T, Failure>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = Result<T, enable_banking::Error>>,
    {
        let mut waits = self.delays.iter();
        loop {
            match once().await {
                Ok(value) => return Ok(value),
                Err(error) => {
                    let failed = failure(&error);
                    match waits.next() {
                        Some(wait) if failed.retries() => {
                            tracing::info!("syncing, trying again: {error}");
                            tokio::time::sleep(*wait).await;
                        }
                        _ => {
                            tracing::warn!("syncing failed: {error}");
                            return Err(failed);
                        }
                    }
                }
            }
        }
    }

    /// Syncs the accounts that share one uid. Fails only on the database; what
    /// the bank does wrong is in the runs and in the answer.
    async fn group(
        &self,
        uid: &AccountUid,
        targets: &[Target],
    ) -> Result<Option<Problem>, ApiError> {
        let started = Utc::now();
        let today = started.date_naive();
        let mut windows: Vec<Window> = targets
            .iter()
            .map(|t| sync::window(t.history_start, t.last_booked, today))
            .collect();
        let window = Window {
            from: windows.iter().map(|w| w.from).min().unwrap_or(today),
            to: today,
            first: windows.iter().any(|w| w.first),
        };

        if let Some(until) = targets
            .iter()
            .filter_map(|t| t.paused_until)
            .filter(|until| *until > started)
            .max()
        {
            tracing::info!("an account is rate limited until {until}: left out of this sync");
            for (target, window) in targets.iter().zip(&windows) {
                self.write_run(target, window, started, &Counts::default(), Some("paused"))
                    .await?;
            }
            return Ok(Some(Problem::of(Failure::RateLimited)));
        }

        let fetched = self.fetch(uid, &window).await;
        let (balances, transactions, given) = match fetched {
            Ok(fetched) => fetched,
            Err(failed) => {
                let problem = Problem::of(failed);
                if failed == Failure::RateLimited {
                    let until = sync::next_slot(started, self.offset);
                    for target in targets {
                        sqlx::query(
                            "UPDATE accounts SET paused_until = $3 WHERE user_id = $1 AND id = $2",
                        )
                        .bind(self.user_id)
                        .bind(target.id)
                        .bind(until)
                        .execute(self.pool)
                        .await?;
                    }
                }
                for (target, window) in targets.iter().zip(&windows) {
                    self.write_run(
                        target,
                        window,
                        started,
                        &Counts::default(),
                        Some(problem.code),
                    )
                    .await?;
                }
                return Ok(Some(problem));
            }
        };

        // The bank may have given fewer days than wanted.
        for window in &mut windows {
            window.from = window.from.max(given.from);
        }
        let mut stray: Vec<Value> = Vec::new();
        let mut read: Vec<Read> = Vec::new();
        for fetched in transactions {
            match read_one(&fetched) {
                Some(Some(tx)) if targets.iter().any(|t| t.currency == tx.currency) => {
                    read.push(tx)
                }
                // Cancelled, rejected or scheduled: not money that moved.
                Some(None) => {}
                _ => stray.push(fetched.raw),
            }
        }
        // How far back the bank went, in whatever currency.
        let earliest = read
            .iter()
            .filter(|tx| tx.booked)
            .map(|tx| tx.booked_on)
            .min();
        for (index, (target, window)) in targets.iter().zip(&windows).enumerate() {
            let mine: Vec<&Read> = read
                .iter()
                .filter(|tx| tx.currency == target.currency)
                .collect();
            let mut counts = Counts {
                received: mine.len(),
                unread: if index == 0 {
                    std::mem::take(&mut stray)
                } else {
                    Vec::new()
                },
                ..Counts::default()
            };
            let mut tx = self.pool.begin().await?;
            self.store(
                &mut tx,
                target,
                window,
                &mine,
                &balances,
                &mut counts,
                today,
            )
            .await?;
            self.store_gap(&mut tx, target, window, earliest).await?;
            self.write_run_in(&mut tx, target, window, started, &counts, None)
                .await?;
            tx.commit().await?;
        }
        Ok(None)
    }

    /// The balances, the transactions, and the days they are of: fewer than
    /// `window` if the bank refuses that many.
    async fn fetch(
        &self,
        uid: &AccountUid,
        window: &Window,
    ) -> Result<(Vec<Balance>, Vec<FetchedTransaction>, Window), Failure> {
        let balances = self.call(|| self.api.balances(uid)).await?;
        let mut asked = *window;
        // Enable Banking doesn't say how far back a bank goes, but finds it.
        let mut longest = window.first;
        loop {
            match self.transactions(uid, &asked, longest).await {
                Ok(transactions) => return Ok((balances, transactions, asked)),
                Err(Failure::Period) => {
                    let Some(fewer) = sync::narrower(&asked) else {
                        return Err(Failure::Period);
                    };
                    tracing::info!(
                        "the bank refused the days since {}: asking since {}",
                        asked.from,
                        fewer.from
                    );
                    asked = fewer;
                    longest = false;
                }
                Err(failed) => return Err(failed),
            }
        }
    }

    /// Every page of the transactions of `window`.
    async fn transactions(
        &self,
        uid: &AccountUid,
        window: &Window,
        longest: bool,
    ) -> Result<Vec<FetchedTransaction>, Failure> {
        let query = TransactionQuery {
            date_from: Some(window.from),
            date_to: Some(window.to),
            longest,
        };
        let mut transactions = Vec::new();
        let mut key: Option<String> = None;
        loop {
            let page = self
                .call(|| self.api.transactions(uid, &query, key.as_deref()))
                .await?;
            transactions.extend(page.transactions);
            match page.continuation_key {
                // A bank that hands back the same key would never end.
                Some(next) if Some(&next) != key.as_ref() => key = Some(next),
                _ => break,
            }
        }
        Ok(transactions)
    }

    /// Writes what came for one account: booked transactions insert only, the
    /// pending ones replace the ones before, and the balances.
    #[allow(clippy::too_many_arguments)]
    async fn store(
        &self,
        db: &mut PgConnection,
        target: &Target,
        window: &Window,
        transactions: &[&Read],
        balances: &[Balance],
        counts: &mut Counts,
        today: NaiveDate,
    ) -> Result<(), ApiError> {
        let (booked, pending): (Vec<&Read>, Vec<&Read>) =
            transactions.iter().copied().partition(|tx| tx.booked);

        let fields: Vec<Fields<'_>> = booked
            .iter()
            .map(|tx| Fields {
                entry_reference: tx.entry_reference.as_deref(),
                transaction_id: tx.transaction_id.as_deref(),
                booked_on: Some(tx.booked_on),
                value_on: tx.value_on,
                amount_minor: tx.amount_minor,
                currency: &tx.currency,
                counterparty_iban: tx.counterparty_iban.as_deref(),
                counterparty_name: tx.counterparty_name.as_deref(),
                description: &tx.description,
            })
            .collect();
        let ids = sync::tx_ids(&target.identity, &fields);
        let mut rows = Rows::default();
        for (tx, id) in booked.iter().zip(&ids) {
            let provider_tx_id = match id {
                TxId::Given(_, id) => id.clone(),
                TxId::ToHash(text) => format!("h:{}", hex(&Sha256::digest(text))),
            };
            rows.push(
                tx,
                json!({ "id_rule": id.rule().as_str(), "transaction": tx.raw }),
            );
            rows.provider_tx_id.push(provider_tx_id);
        }
        let inserted: Vec<Uuid> = sqlx::query_scalar(
            "INSERT INTO transactions
                 (user_id, account_id, currency, source, provider_tx_id, booked_on, value_on,
                  amount_minor, description, counterparty_name, counterparty_iban, raw)
             SELECT $1, $2, $3, 'import', r.id, r.booked_on, r.value_on, r.amount, r.description,
                    r.name, r.iban, r.raw::jsonb
             FROM unnest($4::text[], $5::date[], $6::date[], $7::bigint[], $8::text[], $9::text[],
                         $10::text[], $11::text[])
                  AS r(id, booked_on, value_on, amount, description, name, iban, raw)
             ON CONFLICT (account_id, provider_tx_id) DO NOTHING
             RETURNING id",
        )
        .bind(self.user_id)
        .bind(target.id)
        .bind(&target.currency)
        .bind(&rows.provider_tx_id)
        .bind(&rows.booked_on)
        .bind(&rows.value_on)
        .bind(&rows.amount)
        .bind(&rows.description)
        .bind(&rows.name)
        .bind(&rows.iban)
        .bind(&rows.raw)
        .fetch_all(&mut *db)
        .await?;
        counts.inserted = inserted.len();
        counts.known = booked.len() - inserted.len();

        sqlx::query("DELETE FROM pending_transactions WHERE user_id = $1 AND account_id = $2")
            .bind(self.user_id)
            .bind(target.id)
            .execute(&mut *db)
            .await?;
        let mut rows = Rows::default();
        for tx in &pending {
            rows.push(tx, tx.raw.clone());
        }
        sqlx::query(
            "INSERT INTO pending_transactions
                 (user_id, account_id, currency, booked_on, value_on, amount_minor, description,
                  counterparty_name, counterparty_iban, raw)
             SELECT $1, $2, $3, r.booked_on, r.value_on, r.amount, r.description, r.name, r.iban,
                    r.raw::jsonb
             FROM unnest($4::date[], $5::date[], $6::bigint[], $7::text[], $8::text[], $9::text[],
                         $10::text[])
                  AS r(booked_on, value_on, amount, description, name, iban, raw)",
        )
        .bind(self.user_id)
        .bind(target.id)
        .bind(&target.currency)
        .bind(&rows.booked_on)
        .bind(&rows.value_on)
        .bind(&rows.amount)
        .bind(&rows.description)
        .bind(&rows.name)
        .bind(&rows.iban)
        .bind(&rows.raw)
        .execute(&mut *db)
        .await?;
        counts.pending = pending.len();

        self.store_balances(db, target, balances, counts, today)
            .await?;

        if window.first || target.history_start.is_none() {
            let start = sync::history_start(booked.iter().map(|tx| tx.booked_on), window);
            sqlx::query("UPDATE accounts SET history_start = $3 WHERE user_id = $1 AND id = $2")
                .bind(self.user_id)
                .bind(target.id)
                .bind(start)
                .execute(&mut *db)
                .await?;
        }
        sqlx::query(
            "UPDATE accounts SET paused_until = NULL, synced_at = now()
             WHERE user_id = $1 AND id = $2",
        )
        .bind(self.user_id)
        .bind(target.id)
        .execute(&mut *db)
        .await?;
        Ok(())
    }

    /// After a while without syncs, the days the bank no longer gave (spec 02,
    /// "Gaps").
    async fn store_gap(
        &self,
        db: &mut PgConnection,
        target: &Target,
        window: &Window,
        earliest: Option<NaiveDate>,
    ) -> Result<(), ApiError> {
        let Some(last) = target.synced_at else {
            return Ok(());
        };
        let Some(gap) = sync::gap(last.date_naive(), target.last_booked, earliest, window) else {
            return Ok(());
        };
        tracing::info!("the bank no longer gives some days of an account: a gap");
        sqlx::query(
            "INSERT INTO account_gaps (user_id, account_id, from_on, to_on, reason)
             VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING",
        )
        .bind(self.user_id)
        .bind(target.id)
        .bind(gap.from)
        .bind(gap.to)
        .bind(match self.trigger {
            Trigger::Renewal | Trigger::First => "consent_lapsed",
            Trigger::Scheduled | Trigger::OnDemand => "not_synced",
        })
        .execute(&mut *db)
        .await?;
        Ok(())
    }

    /// One row per reported balance in the account's currency; the booked one
    /// anchors. Before it is written, the balance Rahvo derives for its day, from
    /// an anchor of an earlier day, is compared with it.
    async fn store_balances(
        &self,
        db: &mut PgConnection,
        target: &Target,
        balances: &[Balance],
        counts: &mut Counts,
        today: NaiveDate,
    ) -> Result<(), ApiError> {
        let mine: Vec<(&str, NaiveDate, i64)> = balances
            .iter()
            .filter(|b| b.amount.currency == target.currency)
            .filter_map(|b| {
                let day = b
                    .reference_date
                    .or(b.last_change_date_time.map(|at| at.date_naive()))
                    .unwrap_or(today);
                let amount = sync::minor_units(&b.amount.amount, &b.amount.currency)?;
                Some((b.kind.as_str(), day, amount))
            })
            .collect();
        let said = mine.iter().map(|(kind, day, _)| (*kind, *day));
        let anchor = if target.is_card {
            sync::card_anchor(said)
        } else {
            sync::anchor(said)
        };
        if let Some(anchor) = anchor {
            let (_, day, reported) = mine[anchor];
            counts.balance_off_minor = self
                .derived_balance(db, target, day)
                .await?
                .map(|derived| reported - derived);
        }
        for (index, &(kind, day, amount)) in mine.iter().enumerate() {
            sqlx::query(
                "INSERT INTO balance_snapshots
                     (user_id, account_id, source, amount_minor, currency, reference_date,
                      balance_type, anchor)
                 VALUES ($1, $2, 'import', $3, $4, $5, $6, $7)",
            )
            .bind(self.user_id)
            .bind(target.id)
            .bind(amount)
            .bind(&target.currency)
            .bind(day)
            .bind(kind)
            .bind(Some(index) == anchor)
            .execute(&mut *db)
            .await?;
        }
        Ok(())
    }

    /// What Rahvo thinks the account held at the end of `day`, from an anchor of
    /// an earlier one.
    async fn derived_balance(
        &self,
        db: &mut PgConnection,
        target: &Target,
        day: NaiveDate,
    ) -> Result<Option<i64>, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT (b.amount_minor + COALESCE((
                        SELECT sum(t.amount_minor) FROM transactions t
                        WHERE t.account_id = b.account_id AND t.user_id = b.user_id
                          AND t.voided_at IS NULL
                          AND t.booked_on > b.reference_date AND t.booked_on <= $3), 0))::bigint
             FROM balance_snapshots b
             WHERE b.user_id = $1 AND b.account_id = $2 AND b.anchor AND b.reference_date < $3
             ORDER BY b.reference_date DESC, b.created_at DESC LIMIT 1",
        )
        .bind(self.user_id)
        .bind(target.id)
        .bind(day)
        .fetch_optional(db)
        .await
    }

    async fn write_run(
        &self,
        target: &Target,
        window: &Window,
        started: DateTime<Utc>,
        counts: &Counts,
        error: Option<&str>,
    ) -> Result<(), ApiError> {
        let mut db = self.pool.acquire().await?;
        self.write_run_in(&mut db, target, window, started, counts, error)
            .await
    }

    async fn write_run_in(
        &self,
        db: &mut PgConnection,
        target: &Target,
        window: &Window,
        started: DateTime<Utc>,
        counts: &Counts,
        error: Option<&str>,
    ) -> Result<(), ApiError> {
        // An account seen before, in a connection made again, is renewed.
        let trigger = match (target.history_start, self.trigger) {
            (None, _) => Trigger::First,
            (Some(_), Trigger::First) => Trigger::Renewal,
            (Some(_), trigger) => trigger,
        };
        let number = |value: usize| i32::try_from(value).unwrap_or(i32::MAX);
        sqlx::query(
            "INSERT INTO sync_runs
                 (user_id, connection_id, account_id, trigger, date_from, date_to, started_at,
                  received, inserted, known, pending, balance_off_minor, error, unread)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14::jsonb)",
        )
        .bind(self.user_id)
        .bind(self.connection_id)
        .bind(target.id)
        .bind(trigger.as_str())
        .bind(window.from)
        .bind(window.to)
        .bind(started)
        .bind(number(counts.received))
        .bind(number(counts.inserted))
        .bind(number(counts.known))
        .bind(number(counts.pending))
        .bind(counts.balance_off_minor)
        .bind(error)
        .bind(Value::Array(counts.unread.clone()).to_string())
        .execute(db)
        .await?;
        Ok(())
    }
}

/// Writes the imported history of the account `from` again on the account
/// `to`, in the same currency: booked transactions, reported balances and the
/// pending ones. Its runs and gaps follow. For a merge, before `from` goes.
pub(crate) async fn copy_history(
    db: &mut PgConnection,
    user_id: Uuid,
    from: Uuid,
    to: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO transactions
             (user_id, account_id, currency, source, provider_tx_id, booked_on, value_on,
              amount_minor, description, counterparty_name, counterparty_iban, raw, created_at)
         SELECT user_id, $3, currency, source, provider_tx_id, booked_on, value_on, amount_minor,
                description, counterparty_name, counterparty_iban, raw, created_at
         FROM transactions WHERE user_id = $1 AND account_id = $2 AND source = 'import'
         ON CONFLICT (account_id, provider_tx_id) DO NOTHING",
    )
    .bind(user_id)
    .bind(from)
    .bind(to)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "INSERT INTO balance_snapshots
             (user_id, account_id, source, amount_minor, currency, reference_date, created_at,
              balance_type, anchor, off_minor, checked_at)
         SELECT user_id, $3, source, amount_minor, currency, reference_date, created_at,
                balance_type, anchor, off_minor, checked_at
         FROM balance_snapshots WHERE user_id = $1 AND account_id = $2 AND source = 'import'",
    )
    .bind(user_id)
    .bind(from)
    .bind(to)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "INSERT INTO pending_transactions
             (user_id, account_id, currency, booked_on, value_on, amount_minor, description,
              counterparty_name, counterparty_iban, raw, seen_at)
         SELECT user_id, $3, currency, booked_on, value_on, amount_minor, description,
                counterparty_name, counterparty_iban, raw, seen_at
         FROM pending_transactions WHERE user_id = $1 AND account_id = $2",
    )
    .bind(user_id)
    .bind(from)
    .bind(to)
    .execute(&mut *db)
    .await?;
    // What a Trading 212 account has besides.
    sqlx::query(
        "INSERT INTO investment_fills
             (user_id, account_id, currency, provider_fill_id, provider_order_id, kind, ticker,
              isin, name, side, quantity, price, instrument_currency, net_value_minor, fx_rate,
              taxes, filled_at, raw, created_at)
         SELECT user_id, $3, currency, provider_fill_id, provider_order_id, kind, ticker, isin,
                name, side, quantity, price, instrument_currency, net_value_minor, fx_rate, taxes,
                filled_at, raw, created_at
         FROM investment_fills WHERE user_id = $1 AND account_id = $2
         ON CONFLICT (account_id, provider_fill_id) DO NOTHING",
    )
    .bind(user_id)
    .bind(from)
    .bind(to)
    .execute(&mut *db)
    .await?;
    for table in ["position_snapshots", "investment_histories"] {
        // The names are constants of this program, never input.
        sqlx::query(&format!(
            "UPDATE {table} SET account_id = $3 WHERE user_id = $1 AND account_id = $2"
        ))
        .bind(user_id)
        .bind(from)
        .bind(to)
        .execute(&mut *db)
        .await?;
    }
    for follow in [
        "UPDATE sync_runs SET account_id = $3 WHERE user_id = $1 AND account_id = $2",
        "UPDATE account_gaps SET account_id = $3 WHERE user_id = $1 AND account_id = $2",
    ] {
        sqlx::query(follow)
            .bind(user_id)
            .bind(from)
            .bind(to)
            .execute(&mut *db)
            .await?;
    }
    Ok(())
}

/// Columns to insert many rows at once with `unnest`.
#[derive(Default)]
struct Rows {
    provider_tx_id: Vec<String>,
    booked_on: Vec<NaiveDate>,
    value_on: Vec<Option<NaiveDate>>,
    amount: Vec<i64>,
    description: Vec<String>,
    name: Vec<Option<String>>,
    iban: Vec<Option<String>>,
    raw: Vec<String>,
}

impl Rows {
    fn push(&mut self, tx: &Read, raw: Value) {
        self.booked_on.push(tx.booked_on);
        self.value_on.push(tx.value_on);
        self.amount.push(tx.amount_minor);
        self.description.push(tx.description.clone());
        self.name.push(tx.counterparty_name.clone());
        self.iban.push(tx.counterparty_iban.clone());
        self.raw.push(raw.to_string());
    }
}

/// A transaction as Rahvo stores it: `None` when it can't be read, `Some(None)`
/// when it is no money that moved (cancelled, rejected, scheduled).
fn read_one(fetched: &FetchedTransaction) -> Option<Option<Read>> {
    let tx = fetched.read.as_ref()?;
    let booked = match tx.status {
        TransactionStatus::Booked => true,
        TransactionStatus::Pending | TransactionStatus::Hold => false,
        TransactionStatus::Cancelled
        | TransactionStatus::Rejected
        | TransactionStatus::Scheduled => return Some(None),
        TransactionStatus::Other => return None,
    };
    let amount = sync::minor_units(&tx.amount.amount, &tx.amount.currency)?.abs();
    let amount_minor = match tx.direction {
        Direction::In => amount,
        Direction::Out => -amount,
    };
    let booked_on = if booked {
        tx.booking_date.or(tx.value_date)?
    } else {
        tx.booking_date
            .or(tx.transaction_date)
            .or(tx.value_date)
            .unwrap_or_else(|| Utc::now().date_naive())
    };
    let (party, account) = match tx.direction {
        Direction::Out => (&tx.creditor, &tx.creditor_account),
        Direction::In => (&tx.debtor, &tx.debtor_account),
    };
    let text = |value: Option<&str>| {
        value
            .map(|v| v.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|v| !v.is_empty())
    };
    let description = tx
        .remittance_information
        .as_ref()
        .and_then(|lines| text(Some(lines.join(" ").as_str())))
        .or_else(|| {
            text(
                tx.bank_transaction_code
                    .as_ref()
                    .and_then(|code| code.description.as_deref()),
            )
        })
        .or_else(|| text(tx.note.as_deref()))
        .unwrap_or_default();
    Some(Some(Read {
        booked,
        booked_on,
        value_on: tx.value_date,
        amount_minor,
        currency: tx.amount.currency.clone(),
        description,
        counterparty_name: text(party.as_ref().and_then(|p| p.name.as_deref())),
        counterparty_iban: account
            .as_ref()
            .and_then(|a| a.iban.as_deref())
            .map(|iban| iban.replace(' ', "").to_uppercase())
            .filter(|iban| !iban.is_empty()),
        entry_reference: tx.entry_reference.clone(),
        transaction_id: tx.transaction_id.clone(),
        raw: fetched.raw.clone(),
    }))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_person_is_the_first_forwarded_address() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", "203.0.113.7, 10.0.0.1".parse().unwrap());
        headers.insert(header::USER_AGENT, "Firefox".parse().unwrap());
        let psu = psu(&headers);
        assert_eq!(psu.ip_address, Some("203.0.113.7".parse().unwrap()));
        assert_eq!(psu.user_agent.as_deref(), Some("Firefox"));
        assert_eq!(super::psu(&HeaderMap::new()), Psu::default());
    }

    #[test]
    fn hashes_are_hex() {
        assert_eq!(hex(&[0, 15, 255]), "000fff");
    }

    #[test]
    fn a_service_unavailable_bank_does_not_count() {
        let error = |kind, status| enable_banking::Error {
            kind,
            endpoint: "GET /accounts/{uid}/transactions",
            status,
            reason: None,
        };
        assert_eq!(
            failure(&error(ErrorKind::Unavailable, Some(503))),
            Failure::Unavailable
        );
        assert_eq!(
            failure(&error(ErrorKind::Unavailable, None)),
            Failure::Network
        );
        assert_eq!(
            failure(&error(ErrorKind::Unauthorized, Some(401))),
            Failure::SessionEnded
        );
    }
}
