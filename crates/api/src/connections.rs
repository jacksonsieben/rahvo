//! Connecting a bank (spec 02, "Connecting a bank" and "Account identity across
//! sessions"), and the accounts it brings.
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/banks?country=PT` | the banks of a country, kept for a day |
//! | `POST /api/connections` | starts signing in at a bank: answers where to go |
//! | `GET /api/connections/callback` | public: where the bank sends the person back |
//! | `GET /api/connections` | the user's bank connections |
//! | `PATCH /api/accounts/{id}` | renames an account, changes its kind, tracks it or not |
//! | `POST /api/accounts/{id}/merge` | an account kept by hand takes the place of a connected one |
//!
//! The way back from the bank is a browser page, not a call of the app: it
//! answers with a redirect to `/accounts?connected=<id>`, or to
//! `/accounts?bank_error=<code>` (and `&reason=<the bank's code>`), which the
//! app shows in the person's language.

use std::collections::HashMap;

use api_types::{bank as api, month as month_api};
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::Utc;
use rahvo_domain::{
    bank::{self, AUTHORIZATION_MINUTES, BankAccount, Identity, Status},
    record,
};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, Postgres, Transaction};
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::{CurrentUser, session},
    enable_banking::{
        self, Access, Account, AccountKind as BankKind, AccountUid, AuthorizationRequest, BankRef,
        ErrorKind, PsuType, SessionId,
    },
    https::encode_form,
    json::{JsonBody, PathParam, QueryParams},
    month::load::unexpected,
    open_banking::OpenBanking,
    record::{domain_kind, list_accounts},
    trading212::Environment,
    vault::{ACCOUNT_UID, CONNECTION_SESSION, VaultError},
};

/// The address banks send people back to, after the server's own.
pub const CALLBACK_PATH: &str = "/api/connections/callback";

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/banks", get(banks))
        .route("/api/connections", get(connections).post(start))
        .route("/api/accounts/{id}", axum::routing::patch(update_account))
        .route("/api/accounts/{id}/merge", post(merge))
}

pub(crate) fn public() -> Router<AppState> {
    Router::new().route(CALLBACK_PATH, get(callback))
}

fn open_banking(state: &AppState) -> Result<&OpenBanking, ApiError> {
    state.open_banking.as_deref().ok_or_else(|| {
        ApiError::conflict(
            "open_banking_off",
            "This server has no open banking credentials: banks can't be connected",
        )
    })
}

fn country(value: &str) -> Result<String, ApiError> {
    bank::country(value).ok_or_else(|| {
        ApiError::new(
            StatusCode::BAD_REQUEST,
            "country_invalid",
            "The country is two letters, like PT",
        )
    })
}

/// Enable Banking or the bank failed: logged, and answered without its detail.
fn unavailable(error: &enable_banking::Error) -> ApiError {
    tracing::warn!("connecting a bank: {error}");
    ApiError::new(
        StatusCode::BAD_GATEWAY,
        "bank_unavailable",
        "The bank or Enable Banking didn't answer: try again in a moment",
    )
}

/* ---------------------------------------------------------------- banks */

#[derive(serde::Deserialize)]
struct CountryQuery {
    country: String,
}

async fn banks(
    State(state): State<AppState>,
    QueryParams(query): QueryParams<CountryQuery>,
) -> Result<Json<Vec<api::Bank>>, ApiError> {
    let open = open_banking(&state)?;
    let country = country(&query.country)?;
    let found = open.banks(&country).await.map_err(|e| unavailable(&e))?;
    let mut banks: Vec<api::Bank> = found
        .iter()
        .map(|bank| api::Bank {
            name: bank.name.clone(),
            country: bank.country.clone(),
            consent_days: consent_days(bank.maximum_consent_validity),
            beta: bank.beta,
        })
        .collect();
    banks.sort_by_cached_key(|bank| bank.name.to_lowercase());
    Ok(Json(banks))
}

fn consent_days(maximum_seconds: i64) -> u32 {
    let now = Utc::now();
    let days = (bank::consent_until(now, maximum_seconds) - now).num_days();
    u32::try_from(days).unwrap_or(0)
}

/* ---------------------------------------------------------------- start */

async fn start(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    JsonBody(body): JsonBody<api::NewConnection>,
) -> Result<Json<api::ConnectionStarted>, ApiError> {
    let open = open_banking(&state)?;
    let country = country(&body.country)?;
    let banks = open.banks(&country).await.map_err(|e| unavailable(&e))?;
    let bank = banks
        .iter()
        .find(|bank| bank.name == body.bank)
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::NOT_FOUND,
                "bank_unknown",
                "Enable Banking has no such bank in this country",
            )
        })?;
    let redirect_url = callback_url(open, &headers)?;

    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let state_value = URL_SAFE_NO_PAD.encode(bytes);
    // Old attempts of this user are of no use any more.
    sqlx::query(
        "DELETE FROM connection_starts
         WHERE user_id = $1 AND (used_at IS NOT NULL OR expires_at <= now())",
    )
    .bind(user.id)
    .execute(&state.pool)
    .await?;
    let start_id: Uuid = sqlx::query_scalar(
        "INSERT INTO connection_starts (user_id, state_hash, institution, country, expires_at)
         VALUES ($1, $2, $3, $4, now() + make_interval(mins => $5)) RETURNING id",
    )
    .bind(user.id)
    .bind(hash(&state_value))
    .bind(&bank.name)
    .bind(&country)
    .bind(i32::try_from(AUTHORIZATION_MINUTES).expect("a few minutes"))
    .fetch_one(&state.pool)
    .await?;

    let request = AuthorizationRequest {
        access: Access {
            valid_until: bank::consent_until(Utc::now(), bank.maximum_consent_validity),
        },
        bank: BankRef {
            name: bank.name.clone(),
            country: country.clone(),
        },
        state: state_value,
        redirect_url,
        psu_type: PsuType::Personal,
        language: None,
    };
    match open.api.authorize(&request).await {
        Ok(started) => Ok(Json(api::ConnectionStarted { url: started.url })),
        Err(error) => {
            sqlx::query("DELETE FROM connection_starts WHERE id = $1 AND user_id = $2")
                .bind(start_id)
                .bind(user.id)
                .execute(&state.pool)
                .await?;
            Err(match error.kind {
                ErrorKind::Unavailable | ErrorKind::RateLimited => unavailable(&error),
                _ => {
                    tracing::warn!("starting a bank connection: {error}");
                    ApiError::new(
                        StatusCode::BAD_GATEWAY,
                        "bank_refused",
                        "Enable Banking refused to start signing in at this bank",
                    )
                }
            })
        }
    }
}

/// `https://<domain>/api/connections/callback`: registered at Enable Banking,
/// so a made-up `Host` leads nowhere.
fn callback_url(open: &OpenBanking, headers: &HeaderMap) -> Result<String, ApiError> {
    let base = match &open.public_url {
        Some(url) => url.trim_end_matches('/').to_owned(),
        None => {
            let host = headers
                .get(header::HOST)
                .and_then(|host| host.to_str().ok())
                .ok_or_else(|| {
                    tracing::error!("a request without a Host: set RAHVO_PUBLIC_URL");
                    ApiError::internal()
                })?;
            let scheme = if session::is_https(headers) {
                "https"
            } else {
                "http"
            };
            format!("{scheme}://{host}")
        }
    };
    Ok(format!("{base}{CALLBACK_PATH}"))
}

fn hash(state: &str) -> Vec<u8> {
    Sha256::digest(state.as_bytes()).to_vec()
}

/* ------------------------------------------------------------- callback */

/// Why connecting failed, as the app is told.
#[derive(Debug)]
enum Failure {
    /// The state is unknown, used or older than 15 minutes.
    Expired,
    /// The person said no at the bank.
    Cancelled,
    /// Another person is signed in in this browser.
    OtherUser,
    /// The bank or Enable Banking said no; its code, when it gave one.
    Refused(Option<String>),
    /// They didn't answer.
    Unavailable(Option<String>),
    /// The consent gives no account Rahvo can read.
    NoAccounts,
    /// This server has no credentials (any more).
    Off,
    Server,
}

impl Failure {
    fn code(&self) -> &'static str {
        match self {
            Self::Expired => "expired",
            Self::Cancelled => "cancelled",
            Self::OtherUser => "other_user",
            Self::Refused(_) => "refused",
            Self::Unavailable(_) => "unavailable",
            Self::NoAccounts => "no_accounts",
            Self::Off => "open_banking_off",
            Self::Server => "server",
        }
    }

    fn reason(&self) -> Option<&str> {
        match self {
            Self::Refused(reason) | Self::Unavailable(reason) => reason.as_deref(),
            _ => None,
        }
    }
}

impl From<sqlx::Error> for Failure {
    fn from(error: sqlx::Error) -> Self {
        tracing::error!(%error, "database error while connecting a bank");
        Self::Server
    }
}

impl From<VaultError> for Failure {
    fn from(error: VaultError) -> Self {
        tracing::error!("cannot encrypt a bank session: {error}");
        Self::Server
    }
}

impl From<ApiError> for Failure {
    fn from(_: ApiError) -> Self {
        Self::Server
    }
}

impl From<enable_banking::Error> for Failure {
    fn from(error: enable_banking::Error) -> Self {
        tracing::warn!("connecting a bank: {error}");
        match error.kind {
            ErrorKind::Unavailable | ErrorKind::RateLimited => Self::Unavailable(error.reason),
            _ => Self::Refused(error.reason),
        }
    }
}

/// A code from the bank or Enable Banking that may be shown: letters and `_`
/// only, so no text of theirs reaches the page.
fn safe_code(code: &str) -> Option<String> {
    (!code.is_empty()
        && code.len() <= 64
        && code.bytes().all(|b| b.is_ascii_alphabetic() || b == b'_'))
    .then(|| code.to_owned())
}

async fn callback(
    State(state): State<AppState>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    match finish(&state, &query, &headers).await {
        Ok(id) => redirect(&format!(
            "/accounts?{}",
            encode_form(&[("connected", &id.to_string())])
        )),
        Err(failure) => {
            tracing::info!("connecting a bank failed: {}", failure.code());
            let mut pairs = vec![("bank_error", failure.code())];
            if let Some(reason) = failure.reason() {
                pairs.push(("reason", reason));
            }
            redirect(&format!("/accounts?{}", encode_form(&pairs)))
        }
    }
}

/// 303, never kept by a cache.
fn redirect(url: &str) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::LOCATION,
        HeaderValue::from_str(url).expect("an escaped query is a valid header"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    (StatusCode::SEE_OTHER, headers).into_response()
}

/// Who started it at which bank, from its `state`.
#[derive(sqlx::FromRow)]
struct Started {
    user_id: Uuid,
    institution: String,
    country: String,
}

/// The way back, up to the new connection. Nothing is left behind on failure.
async fn finish(
    state: &AppState,
    query: &HashMap<String, String>,
    headers: &HeaderMap,
) -> Result<Uuid, Failure> {
    let value = query.get("state").ok_or(Failure::Expired)?;
    // Used once, whatever happens next.
    let started: Started = sqlx::query_as(
        "UPDATE connection_starts SET used_at = now()
         WHERE state_hash = $1 AND used_at IS NULL AND expires_at > now()
         RETURNING user_id, institution, country",
    )
    .bind(hash(value))
    .fetch_optional(&state.pool)
    .await?
    .ok_or(Failure::Expired)?;
    // Signed in as somebody else in this browser: the link went astray.
    if let Some(user) = session::signed_in(&state.pool, headers).await?
        && user.id != started.user_id
    {
        return Err(Failure::OtherUser);
    }
    if let Some(error) = query.get("error") {
        return Err(match error.as_str() {
            "access_denied" | "cancelled" | "canceled" => Failure::Cancelled,
            other => Failure::Refused(safe_code(other)),
        });
    }
    let code = query
        .get("code")
        .filter(|code| !code.is_empty())
        .ok_or(Failure::Refused(None))?;
    let open = state.open_banking.as_deref().ok_or(Failure::Off)?;
    let session = open.api.create_session(code).await?;

    let made = keep(state, open, &started, &session).await;
    if let (Ok(connection_id), Some(open)) = (&made, &state.open_banking) {
        crate::sync::first(
            state.pool.clone(),
            open.clone(),
            started.user_id,
            *connection_id,
        );
    }
    if made.is_err() {
        // No consent is left open at the bank for a connection that isn't.
        if let Err(error) = open.api.delete_session(&session.session_id).await {
            tracing::warn!("cannot end a bank session that failed: {error}");
        }
    }
    made
}

/// One Rahvo account to make or find again.
struct Found<'a> {
    account: &'a Account,
    uid: &'a AccountUid,
    currency: String,
    split: bool,
}

/// The accounts of a session, one per currency. An account without a `uid` is
/// one the consent doesn't let Rahvo read.
async fn accounts_of<'a>(
    open: &OpenBanking,
    accounts: &'a [Account],
) -> Result<Vec<Found<'a>>, Failure> {
    let mut found = Vec::new();
    for account in accounts {
        let Some(uid) = &account.uid else {
            tracing::info!("the bank shares an account that can't be read: left out");
            continue;
        };
        let currencies = if bank::is_currency(&account.currency) {
            vec![account.currency.clone()]
        } else {
            // A multi-currency account: one Rahvo account per currency it holds.
            let balances = open.api.balances(uid).await?;
            bank::currencies(
                &account.currency,
                balances.iter().map(|b| b.amount.currency.as_str()),
            )
        };
        let split = currencies.len() > 1 || currencies.first() != Some(&account.currency);
        for currency in currencies {
            found.push(Found {
                account,
                uid,
                currency,
                split,
            });
        }
    }
    Ok(found)
}

fn bank_account(account: &Account) -> BankAccount<'_> {
    let id = account.account_id.as_ref();
    BankAccount {
        identification_hash: Some(account.identification_hash.as_str()),
        iban: id.and_then(|id| id.iban.as_deref()),
        other_id: id
            .and_then(|id| id.other.as_ref())
            .map(|other| other.identification.as_str()),
        details: account.details.as_deref(),
        product: account.product.as_deref(),
        cash_account_type: match account.kind {
            BankKind::Savings => Some("SVGS"),
            BankKind::Card => Some("CARD"),
            _ => None,
        },
    }
}

/// What a card's account says of the card: the end of its number and its limit
/// in the account's currency.
fn card_details(found: &Found<'_>) -> (Option<String>, Option<i64>) {
    let account = found.account;
    if account.kind != BankKind::Card {
        return (None, None);
    }
    let end = account
        .account_id
        .as_ref()
        .and_then(|id| id.other.as_ref())
        .filter(|other| other.scheme_name.as_deref() == Some("CPAN"))
        .and_then(|other| bank::card_end(&other.identification));
    let limit = account
        .credit_limit
        .as_ref()
        .filter(|limit| limit.currency == found.currency)
        .and_then(|limit| rahvo_domain::sync::minor_units(&limit.amount, &limit.currency))
        .filter(|limit| record::planned(*limit).is_ok());
    (end, limit)
}

fn provider_account_id(institution: &str, found: &Found<'_>) -> String {
    let account = bank_account(found.account);
    match bank::identity(institution, &account, &found.currency, found.split) {
        Identity::Given(id) => id,
        Identity::ToHash(text) => format!("h:{}", URL_SAFE_NO_PAD.encode(Sha256::digest(text))),
    }
}

/// Writes the connection and its accounts, all or nothing.
async fn keep(
    state: &AppState,
    open: &OpenBanking,
    started: &Started,
    session: &enable_banking::NewSession,
) -> Result<Uuid, Failure> {
    let found = accounts_of(open, &session.accounts).await?;
    if found.is_empty() {
        return Err(Failure::NoAccounts);
    }
    let mut tx = state.pool.begin().await?;
    let connection_id: Uuid = sqlx::query_scalar(
        "INSERT INTO connections (user_id, provider, institution, country, consent_expires_at)
         VALUES ($1, 'enablebanking', $2, $3, $4) RETURNING id",
    )
    .bind(started.user_id)
    .bind(&started.institution)
    .bind(&started.country)
    .bind(session.access.valid_until)
    .fetch_one(&mut *tx)
    .await?;
    seal_session(
        &mut tx,
        open,
        started.user_id,
        connection_id,
        &session.session_id,
    )
    .await?;

    for found in &found {
        let account = bank_account(found.account);
        let provider_id = provider_account_id(&started.institution, found);
        let iban = account.iban.map(|iban| iban.replace(' ', ""));
        let (card_end, limit) = card_details(found);
        // The same bank account from an earlier connection: the same row, so
        // its history stays with it.
        let known: Option<Uuid> = sqlx::query_scalar(
            "UPDATE accounts SET connection_id = $3, iban = COALESCE($4, iban),
                                 card_end = COALESCE($5, card_end),
                                 credit_limit_minor = COALESCE($6, credit_limit_minor)
             WHERE user_id = $1 AND provider_account_id = $2 RETURNING id",
        )
        .bind(started.user_id)
        .bind(&provider_id)
        .bind(connection_id)
        .bind(&iban)
        .bind(&card_end)
        .bind(limit)
        .fetch_optional(&mut *tx)
        .await?;
        let id = match known {
            Some(id) => id,
            None => {
                let name = bank::account_name(
                    &started.institution,
                    &account,
                    &found.currency,
                    found.split,
                );
                sqlx::query_scalar(
                    "INSERT INTO accounts (user_id, name, kind, currency, iban, by_hand,
                                           connection_id, provider_account_id, card_end,
                                           credit_limit_minor)
                     VALUES ($1, $2, $3, $4, $5, false, $6, $7, $8, $9) RETURNING id",
                )
                .bind(started.user_id)
                .bind(record::name(&name).unwrap_or_else(|_| started.institution.clone()))
                .bind(bank::kind(&account).as_str())
                .bind(&found.currency)
                .bind(&iban)
                .bind(connection_id)
                .bind(&provider_id)
                .bind(&card_end)
                .bind(limit)
                .fetch_one(&mut *tx)
                .await?
            }
        };
        let sealed = open
            .vault
            .seal(&mut tx, ACCOUNT_UID.of(id), found.uid.secret().as_bytes())
            .await?;
        sqlx::query("UPDATE accounts SET uid_sealed = $3 WHERE user_id = $1 AND id = $2")
            .bind(started.user_id)
            .bind(id)
            .bind(sealed)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    tracing::info!(
        "a bank is connected, with {} account(s): {}",
        found.len(),
        started.institution
    );
    Ok(connection_id)
}

async fn seal_session(
    tx: &mut Transaction<'_, Postgres>,
    open: &OpenBanking,
    user_id: Uuid,
    connection_id: Uuid,
    session: &SessionId,
) -> Result<(), Failure> {
    let sealed = open
        .vault
        .seal(
            tx,
            CONNECTION_SESSION.of(connection_id),
            session.secret().as_bytes(),
        )
        .await?;
    sqlx::query("UPDATE connections SET session_sealed = $3 WHERE user_id = $1 AND id = $2")
        .bind(user_id)
        .bind(connection_id)
        .bind(sealed)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/* ---------------------------------------------------------- connections */

#[derive(sqlx::FromRow)]
struct ConnectionRow {
    id: Uuid,
    provider: String,
    institution: String,
    country: Option<String>,
    status: String,
    consent_expires_at: Option<chrono::DateTime<Utc>>,
    created_at: chrono::DateTime<Utc>,
    synced_at: Option<chrono::DateTime<Utc>>,
    last_error: Option<String>,
    on_demand_at: Option<chrono::DateTime<Utc>>,
    environment: Option<String>,
    key_end: Option<String>,
    key_added_at: Option<chrono::DateTime<Utc>>,
}

async fn connections(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<api::Connection>>, ApiError> {
    list_connections(&state, user.id, None).await.map(Json)
}

/// One connection as the list has it.
pub(crate) async fn one_connection(
    state: &AppState,
    user_id: Uuid,
    id: Uuid,
) -> Result<api::Connection, ApiError> {
    list_connections(state, user_id, Some(id))
        .await?
        .pop()
        .ok_or_else(|| ApiError::not_found("No such connection"))
}

/// The user's connections, oldest first, or only the one `only`. A Trading 212
/// one whose key was erased is not there any more; its account is.
async fn list_connections(
    state: &AppState,
    user_id: Uuid,
    only: Option<Uuid>,
) -> Result<Vec<api::Connection>, ApiError> {
    let rows: Vec<ConnectionRow> = sqlx::query_as(
        "SELECT id, provider, institution, country, status, consent_expires_at, created_at,
                synced_at, last_error, on_demand_at, environment, key_end, key_added_at
         FROM connections
         WHERE user_id = $1 AND ($2::uuid IS NULL OR id = $2)
           AND (provider <> 'trading212' OR credentials_sealed IS NOT NULL)
         ORDER BY created_at, id",
    )
    .bind(user_id)
    .bind(only)
    .fetch_all(&state.pool)
    .await?;
    let now = Utc::now();
    rows.into_iter()
        .map(|row| {
            let stored =
                Status::parse(&row.status).ok_or_else(|| unexpected("status", &row.status))?;
            let trading212 = match (row.environment, row.key_end, row.key_added_at) {
                (Some(environment), Some(key_end), Some(key_added_at)) => {
                    Some(api::Trading212Details {
                        environment: match Environment::parse(&environment) {
                            Some(Environment::Live) => api::Trading212Environment::Live,
                            Some(Environment::Demo) => api::Trading212Environment::Demo,
                            None => return Err(unexpected("environment", &environment)),
                        },
                        key_end,
                        key_added_at,
                        first_sync: state
                            .trading212
                            .as_ref()
                            .and_then(|service| service.first_sync(row.id)),
                    })
                }
                _ => None,
            };
            Ok(api::Connection {
                id: row.id,
                provider: match row.provider.as_str() {
                    "enablebanking" => api::ConnectionProvider::Bank,
                    "trading212" => api::ConnectionProvider::Trading212,
                    other => return Err(unexpected("provider", other)),
                },
                institution: row.institution,
                country: row.country,
                status: match stored.at(row.consent_expires_at, now) {
                    Status::Active => api::ConnectionStatus::Active,
                    Status::Expiring => api::ConnectionStatus::Expiring,
                    Status::Expired => api::ConnectionStatus::Expired,
                    Status::Revoked => api::ConnectionStatus::Revoked,
                    Status::Error => api::ConnectionStatus::Error,
                },
                consent_expires_at: row.consent_expires_at,
                created_at: row.created_at,
                synced_at: row.synced_at,
                last_error: row.last_error,
                sync_again_at: rahvo_domain::sync::on_demand_wait(row.on_demand_at, now),
                trading212,
            })
        })
        .collect()
}

/* -------------------------------------------------------------- accounts */

async fn one_account(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<month_api::Account, ApiError> {
    list_accounts(db, user_id, Some(id))
        .await?
        .pop()
        .ok_or_else(|| ApiError::not_found("No such account"))
}

async fn update_account(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::AccountUpdate>,
) -> Result<Json<month_api::Account>, ApiError> {
    let name = body.name.as_deref().map(record::name).transpose()?;
    let kind = body.kind.map(|kind| domain_kind(kind).as_str());
    let mut db = state.pool.begin().await?;
    crate::transfers::lock(&mut db, user.id).await?;
    let changed = sqlx::query(
        "UPDATE accounts SET name = COALESCE($3, name), kind = COALESCE($4, kind),
                             tracked = COALESCE($5, tracked)
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user.id)
    .bind(id)
    .bind(name)
    .bind(kind)
    .bind(body.tracked)
    .execute(&mut *db)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(ApiError::not_found("No such account"));
    }
    crate::transfers::recompute(&mut db, user.id).await?;
    let account = one_account(&mut db, user.id, id).await?;
    db.commit().await?;
    Ok(Json(account))
}

#[derive(sqlx::FromRow)]
struct MergeRow {
    id: Uuid,
    by_hand: bool,
    currency: String,
    connection_id: Option<Uuid>,
    provider_account_id: Option<String>,
    uid_sealed: Option<Vec<u8>>,
    iban: Option<String>,
    history_start: Option<chrono::NaiveDate>,
    history: bool,
}

/// Spec 02, "External own accounts": the account kept by hand becomes the
/// connected one. Its row stays, so its transactions (written before the
/// connection, and marked by hand) and everything said about them stay too.
/// The connected row, still empty, goes.
async fn merge(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(synced_id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::AccountMerge>,
) -> Result<Json<month_api::Account>, ApiError> {
    let manual_id = body.manual_account_id;
    if manual_id == synced_id {
        return Err(ApiError::bad_request(
            "An account can't be merged into itself",
        ));
    }
    let mut tx = state.pool.begin().await?;
    // A sync of the connection that runs now ends first, and none starts until
    // the merge is done. Taken before the rows, as a sync takes it.
    let connection: Option<Option<Uuid>> =
        sqlx::query_scalar("SELECT connection_id FROM accounts WHERE user_id = $1 AND id = $2")
            .bind(user.id)
            .bind(synced_id)
            .fetch_optional(&mut *tx)
            .await?;
    if let Some(Some(connection_id)) = connection {
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(crate::sync::lock_key(connection_id))
            .execute(&mut *tx)
            .await?;
    }
    crate::transfers::lock(&mut tx, user.id).await?;
    let rows: Vec<MergeRow> = sqlx::query_as(
        "SELECT a.id, a.by_hand, a.currency, a.connection_id, a.provider_account_id,
                a.uid_sealed, a.iban, a.history_start,
                EXISTS (SELECT 1 FROM transactions t
                        WHERE t.user_id = a.user_id AND t.account_id = a.id
                          AND (t.source = 'manual'
                               OR EXISTS (SELECT 1 FROM transaction_flows f
                                          WHERE f.user_id = t.user_id AND f.transaction_id = t.id)
                               OR EXISTS (SELECT 1 FROM transaction_plan_items p
                                          WHERE p.user_id = t.user_id
                                            AND p.transaction_id = t.id)
                               OR EXISTS (SELECT 1 FROM transaction_categories c
                                          WHERE c.user_id = t.user_id
                                            AND c.transaction_id = t.id)
                               OR EXISTS (SELECT 1 FROM transfers x
                                          WHERE x.user_id = t.user_id AND x.source = 'user'
                                            AND t.id IN (x.debit_tx_id, x.credit_tx_id))
                               OR EXISTS (SELECT 1 FROM transfer_rejections x
                                          WHERE x.user_id = t.user_id
                                            AND t.id IN (x.debit_tx_id, x.credit_tx_id))))
                OR EXISTS (SELECT 1 FROM transfers x
                           WHERE x.user_id = a.user_id AND x.source = 'user'
                             AND x.counter_account_id = a.id)
                OR EXISTS (SELECT 1 FROM transfer_rejections x
                           WHERE x.user_id = a.user_id AND x.counter_account_id = a.id)
                    AS history
         FROM accounts a WHERE a.user_id = $1 AND a.id IN ($2, $3)
         ORDER BY a.id FOR UPDATE",
    )
    .bind(user.id)
    .bind(synced_id)
    .bind(manual_id)
    .fetch_all(&mut *tx)
    .await?;
    let find = |id: Uuid| rows.iter().find(|row| row.id == id);
    let (Some(synced), Some(manual)) = (find(synced_id), find(manual_id)) else {
        return Err(ApiError::not_found("No such account"));
    };
    if synced.by_hand {
        return Err(ApiError::conflict(
            "account_not_connected",
            "Only an account of a bank connection takes in one kept by hand",
        ));
    }
    if !manual.by_hand {
        return Err(ApiError::conflict(
            "account_not_by_hand",
            "Only an account kept by hand can be merged into a connected one",
        ));
    }
    if synced.currency != manual.currency {
        return Err(ApiError::conflict(
            "currency_differs",
            "The two accounts hold different currencies",
        ));
    }
    if synced.history {
        return Err(ApiError::conflict(
            "account_has_history",
            "The connected account's transactions were already sorted: it can't take in another",
        ));
    }
    // What the bank sent already (its first sync runs as soon as it is
    // connected, and many banks give long history only then) is written again
    // on the account that stays: the record only grows.
    crate::sync::copy_history(&mut tx, user.id, synced.id, manual.id).await?;
    // The uid is sealed for its row: sealed again for the row that keeps it.
    let uid_sealed = match &synced.uid_sealed {
        Some(sealed) => {
            let open = open_banking(&state)?;
            let uid = open
                .vault
                .open(&mut tx, ACCOUNT_UID.of(synced.id), sealed)
                .await
                .map_err(vault_error)?;
            Some(
                open.vault
                    .seal(&mut tx, ACCOUNT_UID.of(manual.id), &uid)
                    .await
                    .map_err(vault_error)?,
            )
        }
        None => None,
    };
    crate::rules::move_account(&mut tx, user.id, synced.id, manual.id).await?;
    crate::cards::move_account(&mut tx, user.id, synced.id, manual.id).await?;
    sqlx::query("DELETE FROM accounts WHERE user_id = $1 AND id = $2")
        .bind(user.id)
        .bind(synced.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE accounts SET by_hand = false, connection_id = $3, provider_account_id = $4,
                             uid_sealed = $5, iban = COALESCE(iban, $6), history_start = $7
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user.id)
    .bind(manual.id)
    .bind(synced.connection_id)
    .bind(&synced.provider_account_id)
    .bind(uid_sealed)
    .bind(&synced.iban)
    .bind(synced.history_start)
    .execute(&mut *tx)
    .await?;
    crate::transfers::recompute(&mut tx, user.id).await?;
    let account = one_account(&mut tx, user.id, manual.id).await?;
    tx.commit().await?;
    Ok(Json(account))
}

fn vault_error(error: VaultError) -> ApiError {
    tracing::error!("cannot move an account's bank id: {error}");
    ApiError::internal()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_code_of_the_bank_is_shown() {
        assert_eq!(safe_code("ACCESS_DENIED").as_deref(), Some("ACCESS_DENIED"));
        assert_eq!(safe_code("server_error").as_deref(), Some("server_error"));
        for text in ["", "Call +1 555 0100", "<b>", &"A".repeat(65)] {
            assert_eq!(safe_code(text), None, "{text}");
        }
    }

    #[test]
    fn a_consent_lasts_the_most_the_bank_allows_in_whole_days() {
        assert_eq!(consent_days(90 * 86_400), 90);
        assert_eq!(consent_days(400 * 86_400), 180);
    }

    #[test]
    fn a_failure_has_a_code_for_the_app() {
        let failure = Failure::Refused(Some("ASPSP_ERROR".to_owned()));
        assert_eq!(
            (failure.code(), failure.reason()),
            ("refused", Some("ASPSP_ERROR"))
        );
        assert_eq!(Failure::Expired.reason(), None);
    }

    #[test]
    fn only_a_hash_of_the_state_is_kept() {
        assert_eq!(hash("a").len(), 32);
        assert_ne!(hash("a"), hash("b"));
    }
}
