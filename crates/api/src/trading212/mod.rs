//! Investments with Trading 212 (spec 08): connecting an account with a key the
//! person makes there, replacing and erasing the key, and reading it.
//!
//! | Route | What |
//! |---|---|
//! | `POST /api/trading212/connections` | checks a key, then connects its account |
//! | `PUT /api/trading212/connections/{id}/key` | gives the connection another key of the same account |
//! | `DELETE /api/trading212/connections/{id}` | erases the key; the account and its history stay |
//! | `POST /api/trading212/values` | the app opened: reads what the accounts are worth, at most once a minute |
//!
//! `GET /api/connections`, "Sync now" and the list of syncs are the ones banks
//! have ([`crate::connections`], [`crate::sync`]). [`sync`] reads the account.

mod client;
pub mod sync;
mod types;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use api_types::bank as api;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{delete, post, put},
};
use chrono::{DateTime, NaiveDate, Utc};
use rahvo_domain::{
    bank,
    investment::{self, Scope},
    record,
};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

pub use client::{Credentials, Environment, Error, ErrorKind, History, Trading212Api, patient};
pub use types::*;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    background::Background,
    connections::one_connection,
    https,
    json::{JsonBody, PathParam},
    vault::{CONNECTION_CREDENTIALS, Vault, VaultError},
};
use sync::Trigger;

/// What the connection and its account are called at first.
pub const INSTITUTION: &str = "Trading 212";
/// The longest a person waits at the form for a rate limit to end.
const PATIENCE_AT_THE_FORM: Duration = Duration::from_secs(10);

/// What reading Trading 212 accounts needs. Each person brings the key, so all
/// the server has is the vault that seals it.
pub struct Trading212 {
    vault: Vault,
    https: https::Client,
    /// A stand-in for Trading 212, in tests and the preview.
    url: Option<String>,
    /// How long a sync waits before it tries a failed call again.
    retry_delays: Vec<Duration>,
    background: Background,
    /// How far each first sync that runs now has got.
    progress: Mutex<HashMap<Uuid, api::FirstSync>>,
}

impl Trading212 {
    pub fn new(vault: Vault) -> Self {
        Self {
            vault,
            https: https::Client::default(),
            url: None,
            retry_delays: rahvo_domain::sync::RETRY_SECONDS
                .iter()
                .map(|&seconds| Duration::from_secs(seconds))
                .collect(),
            background: Background::default(),
            progress: Mutex::default(),
        }
    }

    /// Calls `{url}/live/api/v0` and `{url}/demo/api/v0` instead of Trading 212.
    pub fn with_url(mut self, url: Option<String>) -> Self {
        self.url = url;
        self
    }

    /// Other waits between tries: none, in tests.
    pub fn with_retry_delays(mut self, delays: Vec<Duration>) -> Self {
        self.retry_delays = delays;
        self
    }

    /// Waits until no sync runs in the background: for tests.
    pub async fn settled(&self) {
        self.background.settled().await;
    }

    fn api(&self, environment: Environment, credentials: Credentials) -> Trading212Api {
        let base = match &self.url {
            Some(url) => format!(
                "{}/{}/api/v0",
                url.trim_end_matches('/'),
                environment.as_str()
            ),
            None => environment.base().to_owned(),
        };
        Trading212Api::at(self.https.clone(), base, credentials)
    }

    /// How far the first sync of a connection has got, while it runs.
    pub(crate) fn first_sync(&self, connection_id: Uuid) -> Option<api::FirstSync> {
        self.progress
            .lock()
            .expect("not poisoned")
            .get(&connection_id)
            .cloned()
    }

    /// Runs a sync in the background.
    fn start(self: &Arc<Self>, pool: &PgPool, user_id: Uuid, id: Uuid, trigger: Trigger) {
        if trigger == Trigger::First {
            // Before the answer to the form, so the app finds it there.
            sync::begin_progress(self, id);
        }
        let (service, pool) = (self.clone(), pool.clone());
        self.background.spawn(async move {
            if let Err(error) = sync::run(&pool, &service, user_id, id, trigger).await {
                tracing::warn!("a Trading 212 sync failed: {}", error.code());
            }
            if trigger == Trigger::First {
                sync::end_progress(&service, id);
            }
        });
    }
}

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/trading212/connections", post(connect))
        .route("/api/trading212/connections/{id}", delete(remove))
        .route("/api/trading212/connections/{id}/key", put(replace_key))
        .route("/api/trading212/values", post(refresh_values))
}

pub(crate) fn service(state: &AppState) -> Result<&Arc<Trading212>, ApiError> {
    state.trading212.as_ref().ok_or_else(|| {
        ApiError::conflict(
            "trading212_off",
            "This server has no master key (RAHVO_SECRET_KEY_FILE) to encrypt a Trading 212 key with",
        )
    })
}

/* ------------------------------------------------------------ the check */

fn refused(code: &'static str, message: impl Into<String>) -> ApiError {
    ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, code, message)
}

fn key_refused() -> ApiError {
    refused(
        "trading212_key_refused",
        "Trading 212 didn't accept this key and secret",
    )
}

/// Why the key's check failed, for the form.
fn check_error(error: &Error) -> ApiError {
    tracing::info!("checking a Trading 212 key: {error}");
    match error.kind {
        ErrorKind::KeyRefused => key_refused(),
        ErrorKind::Missing(scope) => {
            let (code, what) = match scope {
                Scope::Account => ("trading212_scope_account", "Account data"),
                Scope::Portfolio => ("trading212_scope_portfolio", "Portfolio"),
                Scope::Orders => ("trading212_scope_history_orders", "History → Orders"),
                Scope::Dividends => ("trading212_scope_history_dividends", "History → Dividends"),
                Scope::Transactions => (
                    "trading212_scope_history_transactions",
                    "History → Transactions",
                ),
                Scope::Metadata => ("trading212_scope_metadata", "Metadata"),
            };
            refused(
                code,
                format!("This key is missing a permission: turn on {what} in Trading 212"),
            )
        }
        ErrorKind::RateLimited(_)
        | ErrorKind::Unavailable
        | ErrorKind::Refused
        | ErrorKind::Unexpected => ApiError::new(
            StatusCode::BAD_GATEWAY,
            "trading212_unavailable",
            "Trading 212 didn't answer as expected: try again in a moment",
        ),
    }
}

/// Tries everything Rahvo reads, one call per permission. Nothing is stored
/// before all of it passes.
async fn check(api: &Trading212Api) -> Result<Summary, ApiError> {
    let failed = |error: Error| check_error(&error);
    // First and alone: it says whether the key works at all.
    let summary = patient(PATIENCE_AT_THE_FORM, || api.summary())
        .await
        .map_err(failed)?;
    let allows = |scope| patient(PATIENCE_AT_THE_FORM, move || api.allows(scope));
    let (portfolio, orders, dividends, transactions, metadata) = tokio::join!(
        allows(Scope::Portfolio),
        allows(Scope::Orders),
        allows(Scope::Dividends),
        allows(Scope::Transactions),
        allows(Scope::Metadata),
    );
    for answer in [portfolio, orders, dividends, transactions] {
        answer.map_err(failed)?;
    }
    match metadata {
        // Answered once in 50 seconds: a second try at the form is too soon. No
        // sync needs it, so it isn't worth making the person wait.
        Err(Error {
            kind: ErrorKind::RateLimited(_),
            ..
        }) => {}
        answer => answer.map_err(failed)?,
    }
    if !bank::is_currency(&summary.currency) {
        tracing::warn!("Trading 212 gives an account without a currency");
        return Err(ApiError::new(
            StatusCode::BAD_GATEWAY,
            "trading212_unavailable",
            "Trading 212 didn't say which currency the account is in",
        ));
    }
    Ok(summary)
}

/// What finds the same Trading 212 account again under another key. Real and
/// practice accounts are numbered apart.
fn provider_account_id(environment: Environment, summary: &Summary) -> String {
    format!("trading212:{}:{}", environment.as_str(), summary.id)
}

fn ends(day: Option<NaiveDate>) -> Result<Option<DateTime<Utc>>, ApiError> {
    day.map(|day| {
        investment::key_ends(day, Utc::now()).ok_or_else(|| {
            ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "key_date_passed",
                "The day the key ends has passed already",
            )
        })
    })
    .transpose()
}

async fn seal(
    service: &Trading212,
    db: &mut PgConnection,
    connection_id: Uuid,
    credentials: &Credentials,
) -> Result<Vec<u8>, ApiError> {
    let plain = serde_json::to_vec(credentials).map_err(|_| ApiError::internal())?;
    service
        .vault
        .seal(db, CONNECTION_CREDENTIALS.of(connection_id), &plain)
        .await
        .map_err(vault_error)
}

fn vault_error(error: VaultError) -> ApiError {
    tracing::error!("cannot encrypt or open a Trading 212 key: {error}");
    ApiError::internal()
}

/* -------------------------------------------------------------- connect */

#[derive(sqlx::FromRow)]
struct Known {
    id: Uuid,
    currency: String,
    connected: bool,
}

async fn connect(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<api::NewTrading212Connection>,
) -> Result<(StatusCode, Json<api::Connection>), ApiError> {
    let service = service(&state)?;
    let name = record::name(&body.name)?;
    let ends = ends(body.expires_on)?;
    let credentials = Credentials::new(&body.key, &body.secret).ok_or_else(key_refused)?;
    let environment = match body.environment {
        api::Trading212Environment::Live => Environment::Live,
        api::Trading212Environment::Demo => Environment::Demo,
    };
    let summary = check(&service.api(environment, credentials.clone())).await?;
    let provider_id = provider_account_id(environment, &summary);

    let mut tx = state.pool.begin().await?;
    // One at a time: the same key sent twice connects once.
    crate::transfers::lock(&mut tx, user.id).await?;
    let known: Option<Known> = sqlx::query_as(
        "SELECT a.id, a.currency,
                COALESCE(c.credentials_sealed IS NOT NULL, false) AS connected
         FROM accounts a
         LEFT JOIN connections c ON c.id = a.connection_id AND c.user_id = a.user_id
         WHERE a.user_id = $1 AND a.provider_account_id = $2",
    )
    .bind(user.id)
    .bind(&provider_id)
    .fetch_optional(&mut *tx)
    .await?;
    if known.as_ref().is_some_and(|known| known.connected) {
        return Err(ApiError::conflict(
            "trading212_already_connected",
            "This Trading 212 account is connected already: replace its key instead",
        ));
    }
    if known
        .as_ref()
        .is_some_and(|known| known.currency != summary.currency)
    {
        return Err(ApiError::conflict(
            "currency_differs",
            "This Trading 212 account was in another currency before",
        ));
    }

    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO connections
             (user_id, provider, institution, environment, consent_expires_at, key_end,
              key_added_at)
         VALUES ($1, 'trading212', $2, $3, $4, $5, now()) RETURNING id",
    )
    .bind(user.id)
    .bind(INSTITUTION)
    .bind(environment.as_str())
    .bind(ends)
    .bind(investment::key_end(credentials.key()))
    .fetch_one(&mut *tx)
    .await?;
    let sealed = seal(service, &mut tx, id, &credentials).await?;
    sqlx::query("UPDATE connections SET credentials_sealed = $3 WHERE user_id = $1 AND id = $2")
        .bind(user.id)
        .bind(id)
        .bind(sealed)
        .execute(&mut *tx)
        .await?;
    match known {
        // Connected before, and its key erased since: its history goes on.
        Some(known) => {
            sqlx::query(
                "UPDATE accounts SET connection_id = $3, name = $4 WHERE user_id = $1 AND id = $2",
            )
            .bind(user.id)
            .bind(known.id)
            .bind(id)
            .bind(&name)
            .execute(&mut *tx)
            .await?;
        }
        None => {
            sqlx::query(
                "INSERT INTO accounts (user_id, name, kind, currency, by_hand, connection_id,
                                       provider_account_id)
                 VALUES ($1, $2, 'investment', $3, false, $4, $5)",
            )
            .bind(user.id)
            .bind(&name)
            .bind(&summary.currency)
            .bind(id)
            .bind(&provider_id)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    tracing::info!(
        "a Trading 212 account is connected ({})",
        environment.as_str()
    );
    service.start(&state.pool, user.id, id, Trigger::First);
    let connection = one_connection(&state, user.id, id).await?;
    Ok((StatusCode::CREATED, Json(connection)))
}

/* ------------------------------------------------------- the key's life */

fn no_connection() -> ApiError {
    ApiError::not_found("No such Trading 212 connection")
}

async fn replace_key(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::Trading212Key>,
) -> Result<Json<api::Connection>, ApiError> {
    let service = service(&state)?;
    let row: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT c.environment, a.provider_account_id
         FROM connections c
         LEFT JOIN accounts a ON a.connection_id = c.id AND a.user_id = c.user_id
         WHERE c.user_id = $1 AND c.id = $2 AND c.provider = 'trading212'
           AND c.credentials_sealed IS NOT NULL",
    )
    .bind(user.id)
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;
    let (environment, account) = row.ok_or_else(no_connection)?;
    let environment = Environment::parse(&environment)
        .ok_or_else(|| crate::month::load::unexpected("environment", &environment))?;
    let ends = ends(body.expires_on)?;
    let credentials = Credentials::new(&body.key, &body.secret).ok_or_else(key_refused)?;
    let summary = check(&service.api(environment, credentials.clone())).await?;
    if account.as_deref() != Some(&provider_account_id(environment, &summary)) {
        return Err(ApiError::conflict(
            "trading212_other_account",
            "This key belongs to another Trading 212 account",
        ));
    }

    let mut tx = state.pool.begin().await?;
    let sealed = seal(service, &mut tx, id, &credentials).await?;
    let changed = sqlx::query(
        "UPDATE connections
         SET credentials_sealed = $3, key_end = $4, key_added_at = now(),
             consent_expires_at = $5, status = 'active', failing_since = NULL, last_error = NULL
         WHERE user_id = $1 AND id = $2 AND credentials_sealed IS NOT NULL",
    )
    .bind(user.id)
    .bind(id)
    .bind(sealed)
    .bind(investment::key_end(credentials.key()))
    .bind(ends)
    .execute(&mut *tx)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(no_connection());
    }
    tx.commit().await?;
    service.start(&state.pool, user.id, id, Trigger::Renewal);
    Ok(Json(one_connection(&state, user.id, id).await?))
}

/// Erases the key. A sync that runs now stops at its next page. The connection
/// is no longer listed; what it brought stays.
async fn remove(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    crate::transfers::lock(&mut tx, user.id).await?;
    let changed = sqlx::query(
        "UPDATE connections
         SET credentials_sealed = NULL, status = 'revoked', consent_expires_at = NULL,
             failing_since = NULL, last_error = NULL, removed_at = now()
         WHERE user_id = $1 AND id = $2 AND provider = 'trading212'
           AND credentials_sealed IS NOT NULL",
    )
    .bind(user.id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(no_connection());
    }
    // Nothing will arrive in its account any more.
    crate::transfers::recompute(&mut tx, user.id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/* ----------------------------------------------------------- the values */

async fn refresh_values(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<api::ValuesRefreshed>, ApiError> {
    // The app always asks; without a key on this server there is nothing to read.
    let Some(service) = &state.trading212 else {
        return Ok(Json(api::ValuesRefreshed { refreshed: 0 }));
    };
    let mut refreshed = 0;
    for id in sync::claim_values(&state.pool, user.id).await? {
        match sync::run(&state.pool, service, user.id, id, Trigger::Opened).await {
            Ok(crate::sync::Synced::Done) => refreshed += 1,
            Ok(crate::sync::Synced::Merged) => {}
            Err(error) => tracing::warn!("refreshing the values failed: {}", error.code()),
        }
    }
    Ok(Json(api::ValuesRefreshed { refreshed }))
}
