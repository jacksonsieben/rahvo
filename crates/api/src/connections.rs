//! Connecting a bank (spec 02, "Connecting a bank" and "Account identity across
//! sessions"), the accounts it brings, and keeping the access alive ("Consent
//! and renewal").
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/banks?country=PT` | the banks of a country, kept for a day |
//! | `POST /api/connections` | starts signing in at a bank: answers where to go |
//! | `GET /api/connections/callback` | public: where the bank sends the person back |
//! | `GET /api/connections` | the user's bank connections |
//! | `POST /api/connections/{id}/renew` | signs in again at its bank: answers where to go |
//! | `POST /api/connections/{id}/snooze` | puts the warning off for a day |
//! | `DELETE /api/connections/{id}` | ends the access; the accounts and their data stay |
//! | `DELETE /api/connections/{id}/data` | of a removed one: deletes what it imported |
//! | `PATCH /api/accounts/{id}` | renames an account, changes its kind, tracks it or not |
//! | `POST /api/accounts/{id}/merge` | an account kept by hand takes the place of a connected one |
//!
//! The way back from the bank is a browser page, not a call of the app: it
//! answers with a redirect to `/accounts?connected=<id>`, to
//! `/accounts?renewed=<id>` (and `&new=<account ids>` for the accounts it had
//! not before), or to `/accounts?bank_error=<code>` (and `&reason=<the bank's
//! code>`, `&renewing=<id>`), which the app shows in the person's language.

use std::collections::HashMap;

use api_types::{bank as api, month as month_api};
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::Utc;
use rahvo_domain::{
    bank::{self, AUTHORIZATION_MINUTES, BankAccount, Identity, SNOOZE_HOURS, Status},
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
    sync::{Trigger, lock_key, no_connection},
    trading212::Environment,
    vault::{ACCOUNT_UID, CONNECTION_SESSION, VaultError},
};

/// The address banks send people back to, after the server's own.
pub const CALLBACK_PATH: &str = "/api/connections/callback";

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/banks", get(banks))
        .route("/api/connections", get(connections).post(start))
        .route("/api/connections/{id}", delete(remove))
        .route("/api/connections/{id}/renew", post(renew))
        .route("/api/connections/{id}/snooze", post(snooze))
        .route("/api/connections/{id}/data", delete(delete_data))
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
    let country = country(&body.country)?;
    authorize(&state, user.id, &headers, &body.bank, &country, None).await
}

/// The connection flow again, for the same bank (spec 02, "Renewal"). At any
/// time, also after the access ended or was removed.
async fn renew(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    headers: HeaderMap,
) -> Result<Json<api::ConnectionStarted>, ApiError> {
    let (bank, country): (String, String) = sqlx::query_as(
        "SELECT institution, country FROM connections
         WHERE user_id = $1 AND id = $2 AND provider = 'enablebanking'",
    )
    .bind(user.id)
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(no_connection)?;
    authorize(&state, user.id, &headers, &bank, &country, Some(id)).await
}

/// Asks Enable Banking where the user signs in at `bank`, to make a connection
/// or to renew the one given.
async fn authorize(
    state: &AppState,
    user_id: Uuid,
    headers: &HeaderMap,
    bank: &str,
    country: &str,
    renews: Option<Uuid>,
) -> Result<Json<api::ConnectionStarted>, ApiError> {
    let open = open_banking(state)?;
    let banks = open.banks(country).await.map_err(|e| unavailable(&e))?;
    let bank = banks
        .iter()
        .find(|listed| listed.name == bank)
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::NOT_FOUND,
                "bank_unknown",
                "Enable Banking has no such bank in this country",
            )
        })?;
    let redirect_url = callback_url(open, headers)?;

    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let state_value = URL_SAFE_NO_PAD.encode(bytes);
    // Old attempts of this user are of no use any more.
    sqlx::query(
        "DELETE FROM connection_starts
         WHERE user_id = $1 AND (used_at IS NOT NULL OR expires_at <= now())",
    )
    .bind(user_id)
    .execute(&state.pool)
    .await?;
    let start_id: Uuid = sqlx::query_scalar(
        "INSERT INTO connection_starts (user_id, state_hash, institution, country, expires_at, renews)
         VALUES ($1, $2, $3, $4, now() + make_interval(mins => $5), $6) RETURNING id",
    )
    .bind(user_id)
    .bind(hash(&state_value))
    .bind(&bank.name)
    .bind(country)
    .bind(i32::try_from(AUTHORIZATION_MINUTES).expect("a few minutes"))
    .bind(renews)
    .fetch_one(&state.pool)
    .await?;

    let request = AuthorizationRequest {
        access: Access {
            valid_until: bank::consent_until(Utc::now(), bank.maximum_consent_validity),
        },
        bank: BankRef {
            name: bank.name.clone(),
            country: country.to_owned(),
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
                .bind(user_id)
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

/// What a way back that worked did.
struct Kept {
    connection_id: Uuid,
    /// The accounts Rahvo did not have before.
    new_accounts: Vec<Uuid>,
}

async fn callback(
    State(state): State<AppState>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let mut renews = None;
    let pairs = match finish(&state, &query, &headers, &mut renews).await {
        Ok(kept) if renews.is_some() => {
            let mut pairs = vec![("renewed", kept.connection_id.to_string())];
            if !kept.new_accounts.is_empty() {
                let ids: Vec<String> = kept.new_accounts.iter().map(Uuid::to_string).collect();
                pairs.push(("new", ids.join(",")));
            }
            pairs
        }
        Ok(kept) => vec![("connected", kept.connection_id.to_string())],
        Err(failure) => {
            tracing::info!("connecting a bank failed: {}", failure.code());
            let mut pairs = vec![("bank_error", failure.code().to_owned())];
            if let Some(reason) = failure.reason() {
                pairs.push(("reason", reason.to_owned()));
            }
            if let Some(id) = renews {
                pairs.push(("renewing", id.to_string()));
            }
            pairs
        }
    };
    let pairs: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (*k, v.as_str())).collect();
    redirect(&format!("/accounts?{}", encode_form(&pairs)))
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
    renews: Option<Uuid>,
}

/// The way back, up to the new or renewed connection. Nothing is left behind
/// on failure. `renews` becomes the connection being renewed, once this is
/// known to be its owner's browser.
async fn finish(
    state: &AppState,
    query: &HashMap<String, String>,
    headers: &HeaderMap,
    renews: &mut Option<Uuid>,
) -> Result<Kept, Failure> {
    let value = query.get("state").ok_or(Failure::Expired)?;
    // Used once, whatever happens next.
    let started: Started = sqlx::query_as(
        "UPDATE connection_starts SET used_at = now()
         WHERE state_hash = $1 AND used_at IS NULL AND expires_at > now()
         RETURNING user_id, institution, country, renews",
    )
    .bind(hash(value))
    .fetch_optional(&state.pool)
    .await?
    .ok_or(Failure::Expired)?;
    // Signed in as somebody else in this browser: the link went astray.
    if let Some(user) = session::signed_in(state, headers).await?
        && user.id != started.user_id
    {
        return Err(Failure::OtherUser);
    }
    *renews = started.renews;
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
    if let (Ok(kept), Some(open)) = (&made, &state.open_banking) {
        crate::sync::signed_in(
            state.pool.clone(),
            open.clone(),
            started.user_id,
            kept.connection_id,
            match started.renews {
                Some(_) => Trigger::Renewal,
                None => Trigger::First,
            },
            crate::sync::psu(headers),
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
fn card_details(institution: &str, found: &Found<'_>) -> (Option<String>, Option<i64>) {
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
        .map(|given| bank::card_limit(institution, given))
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

/// Lets no sync of the connection run until `tx` ends; waits for one that does.
/// Taken before any row, as a sync takes it.
async fn hold_syncs(
    tx: &mut Transaction<'_, Postgres>,
    connection_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(lock_key(connection_id))
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// The connection's session at Enable Banking, to end it. `None` when it has
/// none, or when it can't be opened any more: then it ends by itself.
async fn open_session(
    db: &mut PgConnection,
    open: &OpenBanking,
    connection_id: Uuid,
    sealed: Option<Vec<u8>>,
) -> Option<SessionId> {
    let opened = open
        .vault
        .open(db, CONNECTION_SESSION.of(connection_id), &sealed?)
        .await;
    match opened.map(String::from_utf8) {
        Ok(Ok(session)) => Some(SessionId::new(session)),
        Ok(Err(_)) => None,
        Err(error) => {
            tracing::warn!("cannot open a bank session to end it: {error}");
            None
        }
    }
}

/// Writes the connection, new or renewed, and its accounts, all or nothing.
/// Then ends the sessions this one takes the place of.
async fn keep(
    state: &AppState,
    open: &OpenBanking,
    started: &Started,
    session: &enable_banking::NewSession,
) -> Result<Kept, Failure> {
    let found = accounts_of(open, &session.accounts).await?;
    if found.is_empty() {
        return Err(Failure::NoAccounts);
    }
    let user_id = started.user_id;
    let provider_ids: Vec<String> = found
        .iter()
        .map(|found| provider_account_id(&started.institution, found))
        .collect();

    let mut tx = state.pool.begin().await?;
    // The connections these accounts are in now, and the one renewed.
    let mut touched: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT connection_id FROM accounts
         WHERE user_id = $1 AND provider_account_id = ANY($2) AND connection_id IS NOT NULL",
    )
    .bind(user_id)
    .bind(&provider_ids)
    .fetch_all(&mut *tx)
    .await?;
    touched.extend(started.renews);
    // Always in the same order, so that two of these never wait for each other.
    touched.sort();
    touched.dedup();
    for id in &touched {
        hold_syncs(&mut tx, *id).await?;
    }

    let mut ended: Vec<SessionId> = Vec::new();
    let connection_id = match started.renews {
        Some(id) => {
            let sealed: Option<Option<Vec<u8>>> = sqlx::query_scalar(
                "SELECT session_sealed FROM connections WHERE user_id = $1 AND id = $2 FOR UPDATE",
            )
            .bind(user_id)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
            // Gone while the person was at the bank.
            let sealed = sealed.ok_or(Failure::Expired)?;
            ended.extend(open_session(&mut tx, open, id, sealed).await);
            sqlx::query(
                "UPDATE connections
                 SET consent_expires_at = $3, status = 'active', failing_since = NULL,
                     last_error = NULL, snoozed_until = NULL, ended_at = NULL, removed_at = NULL
                 WHERE user_id = $1 AND id = $2",
            )
            .bind(user_id)
            .bind(id)
            .bind(session.access.valid_until)
            .execute(&mut *tx)
            .await?;
            // Until the new session shows them again, below. The old ids are of
            // no use, and nothing replaces what was pending.
            stop_accounts(&mut tx, user_id, id).await?;
            sqlx::query(
                "UPDATE accounts SET shared = false WHERE user_id = $1 AND connection_id = $2",
            )
            .bind(user_id)
            .bind(id)
            .execute(&mut *tx)
            .await?;
            id
        }
        None => {
            sqlx::query_scalar(
                "INSERT INTO connections
                     (user_id, provider, institution, country, consent_expires_at)
                 VALUES ($1, 'enablebanking', $2, $3, $4) RETURNING id",
            )
            .bind(user_id)
            .bind(&started.institution)
            .bind(&started.country)
            .bind(session.access.valid_until)
            .fetch_one(&mut *tx)
            .await?
        }
    };
    seal_session(&mut tx, open, user_id, connection_id, &session.session_id).await?;

    let mut new_accounts = Vec::new();
    for (found, provider_id) in found.iter().zip(&provider_ids) {
        let account = bank_account(found.account);
        let iban = account.iban.map(|iban| iban.replace(' ', ""));
        let (card_end, limit) = card_details(&started.institution, found);
        // The same bank account from an earlier session: the same row, so its
        // history stays with it.
        let known: Option<Uuid> = sqlx::query_scalar(
            "UPDATE accounts SET connection_id = $3, iban = COALESCE($4, iban), shared = true,
                                 paused_until = NULL, card_end = COALESCE($5, card_end),
                                 bank_limit_minor = COALESCE($6, bank_limit_minor)
             WHERE user_id = $1 AND provider_account_id = $2 RETURNING id",
        )
        .bind(user_id)
        .bind(provider_id)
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
                let id: Uuid = sqlx::query_scalar(
                    "INSERT INTO accounts (user_id, name, kind, currency, iban, by_hand,
                                           connection_id, provider_account_id, card_end,
                                           bank_limit_minor)
                     VALUES ($1, $2, $3, $4, $5, false, $6, $7, $8, $9) RETURNING id",
                )
                .bind(user_id)
                .bind(record::name(&name).unwrap_or_else(|_| started.institution.clone()))
                .bind(bank::kind(&account).as_str())
                .bind(&found.currency)
                .bind(&iban)
                .bind(connection_id)
                .bind(provider_id)
                .bind(&card_end)
                .bind(limit)
                .fetch_one(&mut *tx)
                .await?;
                new_accounts.push(id);
                id
            }
        };
        let sealed = open
            .vault
            .seal(&mut tx, ACCOUNT_UID.of(id), found.uid.secret().as_bytes())
            .await?;
        sqlx::query("UPDATE accounts SET uid_sealed = $3 WHERE user_id = $1 AND id = $2")
            .bind(user_id)
            .bind(id)
            .bind(sealed)
            .execute(&mut *tx)
            .await?;
    }
    for other in touched.into_iter().filter(|id| *id != connection_id) {
        ended.extend(replace_empty(&mut tx, open, user_id, other, connection_id).await?);
    }
    tx.commit().await?;

    for old in ended.iter().filter(|old| **old != session.session_id) {
        if let Err(error) = open.api.delete_session(old).await {
            tracing::warn!("cannot end the bank session before this one: {error}");
        }
    }
    tracing::info!(
        "a bank is {}, with {} account(s): {}",
        if started.renews.is_some() {
            "renewed"
        } else {
            "connected"
        },
        found.len(),
        started.institution
    );
    Ok(Kept {
        connection_id,
        new_accounts,
    })
}

/// Forgets the ids that let a connection's accounts be read, and what the bank
/// had pending in them: no sync replaces it, and the month would count it for
/// good.
async fn stop_accounts(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    connection_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM pending_transactions p USING accounts a
         WHERE p.user_id = $1 AND a.user_id = $1 AND a.id = p.account_id AND a.connection_id = $2",
    )
    .bind(user_id)
    .bind(connection_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE accounts SET uid_sealed = NULL, paused_until = NULL
         WHERE user_id = $1 AND connection_id = $2",
    )
    .bind(user_id)
    .bind(connection_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Drops the connection `old` if all its accounts went to `new`, so that it
/// asks for no renewal; its runs go along. Answers its session, to end it.
async fn replace_empty(
    tx: &mut Transaction<'_, Postgres>,
    open: &OpenBanking,
    user_id: Uuid,
    old: Uuid,
    new: Uuid,
) -> Result<Option<SessionId>, Failure> {
    let empty: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT 1 FROM accounts WHERE user_id = $1 AND connection_id = $2)",
    )
    .bind(user_id)
    .bind(old)
    .fetch_one(&mut **tx)
    .await?;
    if !empty {
        return Ok(None);
    }
    sqlx::query(
        "UPDATE sync_runs SET connection_id = $3 WHERE user_id = $1 AND connection_id = $2",
    )
    .bind(user_id)
    .bind(old)
    .bind(new)
    .execute(&mut **tx)
    .await?;
    let sealed: Option<Option<Vec<u8>>> = sqlx::query_scalar(
        "DELETE FROM connections WHERE user_id = $1 AND id = $2 RETURNING session_sealed",
    )
    .bind(user_id)
    .bind(old)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(open_session(tx, open, old, sealed.flatten()).await)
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
    snoozed_until: Option<chrono::DateTime<Utc>>,
    ended_at: Option<chrono::DateTime<Utc>>,
    removed_at: Option<chrono::DateTime<Utc>>,
    environment: Option<String>,
    key_end: Option<String>,
    key_added_at: Option<chrono::DateTime<Utc>>,
    sync_offset: i32,
    failing_since: Option<chrono::DateTime<Utc>>,
    edenred_email: Option<String>,
    maintenance_since: Option<chrono::DateTime<Utc>>,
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
/// one whose key was erased, or an Edenred one that was removed, is not there any
/// more; its account is.
async fn list_connections(
    state: &AppState,
    user_id: Uuid,
    only: Option<Uuid>,
) -> Result<Vec<api::Connection>, ApiError> {
    let rows: Vec<ConnectionRow> = sqlx::query_as(
        "SELECT c.id, c.provider, c.institution, c.country, c.status, c.consent_expires_at,
                c.created_at, c.synced_at, c.last_error, c.on_demand_at, c.snoozed_until,
                c.ended_at, c.removed_at, c.environment, c.key_end, c.key_added_at,
                c.sync_offset, c.failing_since, e.email AS edenred_email, e.maintenance_since
         FROM connections c
         LEFT JOIN edenred_connections e ON e.user_id = c.user_id AND e.id = c.id
         WHERE c.user_id = $1 AND ($2::uuid IS NULL OR c.id = $2)
           AND (c.provider <> 'trading212' OR c.credentials_sealed IS NOT NULL)
           AND (c.provider <> 'edenred' OR e.id IS NOT NULL)
         ORDER BY c.created_at, c.id",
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
            let status = stored.at(row.consent_expires_at, now);
            let removed = row.removed_at.is_some();
            // A Trading 212 key is replaced, not renewed: the app says so by itself.
            let bank = row.provider == "enablebanking";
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
                    "edenred" => api::ConnectionProvider::Edenred,
                    other => return Err(unexpected("provider", other)),
                },
                institution: row.institution,
                country: row.country,
                status: match status {
                    Status::Active => api::ConnectionStatus::Active,
                    Status::Expiring => api::ConnectionStatus::Expiring,
                    Status::Expired => api::ConnectionStatus::Expired,
                    Status::Revoked => api::ConnectionStatus::Revoked,
                    Status::Error => api::ConnectionStatus::Error,
                    Status::ReauthRequired => api::ConnectionStatus::ReauthRequired,
                },
                consent_expires_at: row.consent_expires_at,
                created_at: row.created_at,
                synced_at: row.synced_at,
                last_error: row.last_error,
                sync_again_at: rahvo_domain::sync::on_demand_wait(row.on_demand_at, now),
                warning: bank && !removed && status.warns(row.snoozed_until, now),
                stopped_at: match status {
                    _ if !bank => None,
                    Status::Expired => row.consent_expires_at,
                    Status::Revoked => row
                        .removed_at
                        .or(row.ended_at)
                        .or(row.synced_at)
                        .or(Some(row.created_at)),
                    _ => None,
                },
                removed,
                trading212,
                edenred: row
                    .edenred_email
                    .map(|email| api_types::edenred::EdenredDetails {
                        email,
                        next_sync_at: if status.is_over() {
                            None
                        } else {
                            rahvo_domain::edenred::next_slot(now, i64::from(row.sync_offset))
                        },
                        maintenance_since: row.maintenance_since,
                        failing_since: row.failing_since,
                    }),
            })
        })
        .collect()
}

async fn snooze(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    let found = sqlx::query(
        "UPDATE connections SET snoozed_until = $3
         WHERE user_id = $1 AND id = $2 AND provider = 'enablebanking'",
    )
    .bind(user.id)
    .bind(id)
    .bind(Utc::now() + chrono::Duration::hours(SNOOZE_HOURS))
    .execute(&state.pool)
    .await?;
    if found.rows_affected() == 0 {
        return Err(no_connection());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(sqlx::FromRow)]
struct Removing {
    status: String,
    consent_expires_at: chrono::DateTime<Utc>,
    session_sealed: Option<Vec<u8>>,
    removed_at: Option<chrono::DateTime<Utc>>,
}

/// Spec 02, "Removing a connection": the access ends at the bank and what
/// opened it is erased here. The accounts and their transactions stay.
async fn remove(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    hold_syncs(&mut tx, id).await?;
    let connection: Removing = sqlx::query_as(
        "SELECT status, consent_expires_at, session_sealed, removed_at
         FROM connections
         WHERE user_id = $1 AND id = $2 AND provider = 'enablebanking' FOR UPDATE",
    )
    .bind(user.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(no_connection)?;
    if connection.removed_at.is_some() {
        return Ok(StatusCode::NO_CONTENT);
    }
    let over = Status::parse(&connection.status)
        .ok_or_else(|| unexpected("status", &connection.status))?
        .at(Some(connection.consent_expires_at), Utc::now())
        .is_over();
    match state.open_banking.as_deref() {
        Some(open) => {
            let session = open_session(&mut tx, open, id, connection.session_sealed).await;
            if let Some(session) = session
                && let Err(error) = open.api.delete_session(&session).await
            {
                // Erasing the session now would leave the access open at the
                // bank with no way to end it from here: better to try again.
                if !over && matches!(error.kind, ErrorKind::Unavailable | ErrorKind::RateLimited) {
                    return Err(unavailable(&error));
                }
                tracing::warn!("a removed connection's session was not ended: {error}");
            }
        }
        None => tracing::warn!(
            "a connection is removed on a server without credentials: \
             its access ends at the bank by itself"
        ),
    }
    crate::transfers::lock(&mut tx, user.id).await?;
    stop_accounts(&mut tx, user.id, id).await?;
    sqlx::query(
        "UPDATE connections
         SET status = 'revoked', session_sealed = NULL, removed_at = now(), failing_since = NULL,
             last_error = NULL, snoozed_until = NULL
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user.id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    // Without an account there is nothing left to show.
    sqlx::query(
        "DELETE FROM connections c WHERE c.user_id = $1 AND c.id = $2
           AND NOT EXISTS (SELECT 1 FROM accounts a
                           WHERE a.user_id = c.user_id AND a.connection_id = c.id)",
    )
    .bind(user.id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    // Nothing will arrive in its accounts any more.
    crate::transfers::recompute(&mut tx, user.id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes what a removed connection imported, with everything said about it.
/// What the user wrote stays: an account that was kept by hand before it was
/// connected is kept by hand again.
async fn delete_data(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    hold_syncs(&mut tx, id).await?;
    let removed: bool = sqlx::query_scalar(
        "SELECT removed_at IS NOT NULL FROM connections
         WHERE user_id = $1 AND id = $2 AND provider = 'enablebanking' FOR UPDATE",
    )
    .bind(user.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(no_connection)?;
    if !removed {
        return Err(ApiError::conflict(
            "connection_in_use",
            "Remove the connection first: its data can be deleted after that",
        ));
    }
    crate::transfers::lock(&mut tx, user.id).await?;
    let by_hand: Vec<Uuid> = sqlx::query_scalar(
        "SELECT a.id FROM accounts a WHERE a.user_id = $1 AND a.connection_id = $2
           AND (EXISTS (SELECT 1 FROM transactions t
                        WHERE t.user_id = a.user_id AND t.account_id = a.id
                          AND t.source = 'manual')
                OR EXISTS (SELECT 1 FROM balance_snapshots b
                           WHERE b.user_id = a.user_id AND b.account_id = a.id
                             AND b.source = 'manual'))",
    )
    .bind(user.id)
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM accounts WHERE user_id = $1 AND connection_id = $2 AND id <> ALL($3)")
        .bind(user.id)
        .bind(id)
        .bind(&by_hand)
        .execute(&mut *tx)
        .await?;
    for delete in [
        "DELETE FROM transactions
         WHERE user_id = $1 AND account_id = ANY($2) AND source = 'import'",
        "DELETE FROM balance_snapshots
         WHERE user_id = $1 AND account_id = ANY($2) AND source = 'import'",
        "DELETE FROM account_gaps WHERE user_id = $1 AND account_id = ANY($2)",
        "UPDATE accounts SET by_hand = true, connection_id = NULL, provider_account_id = NULL,
                             history_start = NULL, synced_at = NULL, shared = true
         WHERE user_id = $1 AND id = ANY($2)",
    ] {
        sqlx::query(delete)
            .bind(user.id)
            .bind(&by_hand)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("DELETE FROM connections WHERE user_id = $1 AND id = $2")
        .bind(user.id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    crate::transfers::recompute(&mut tx, user.id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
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
    if let Some(kind) = body.kind {
        // A meal card stays one, and nothing else becomes one (spec 10).
        let now: Option<String> =
            sqlx::query_scalar("SELECT kind FROM accounts WHERE user_id = $1 AND id = $2")
                .bind(user.id)
                .bind(id)
                .fetch_optional(&mut *db)
                .await?;
        if now.is_some_and(|now| (now == "meal_card") != (kind == month_api::AccountKind::MealCard))
        {
            return Err(crate::record::meal_card_by_hand_error());
        }
    }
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
    kind: String,
    currency: String,
    connection_id: Option<Uuid>,
    provider_account_id: Option<String>,
    uid_sealed: Option<Vec<u8>>,
    iban: Option<String>,
    history_start: Option<chrono::NaiveDate>,
    synced_at: Option<chrono::DateTime<Utc>>,
    shared: bool,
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
        hold_syncs(&mut tx, connection_id).await?;
    }
    crate::transfers::lock(&mut tx, user.id).await?;
    let rows: Vec<MergeRow> = sqlx::query_as(
        "SELECT a.id, a.by_hand, a.kind, a.currency, a.connection_id, a.provider_account_id,
                a.uid_sealed, a.iban, a.history_start, a.synced_at, a.shared,
                EXISTS (SELECT 1 FROM transactions t
                        WHERE t.user_id = a.user_id AND t.account_id = a.id
                          AND (t.source = 'manual'
                               OR EXISTS (SELECT 1 FROM transaction_flows f
                                          WHERE f.user_id = t.user_id AND f.transaction_id = t.id)
                               OR EXISTS (SELECT 1 FROM transaction_plan_items p
                                          WHERE p.user_id = t.user_id
                                            AND p.transaction_id = t.id)
                               OR EXISTS (SELECT 1 FROM transaction_categories c
                                          WHERE c.user_id = t.user_id AND c.source = 'user'
                                            AND c.transaction_id = t.id)
                               OR EXISTS (SELECT 1 FROM instalment_plans p
                                          WHERE p.user_id = t.user_id
                                            AND p.transaction_id = t.id)
                               OR EXISTS (SELECT 1 FROM instalment_corrections c
                                          WHERE c.user_id = t.user_id
                                            AND t.id IN (c.interest_id, c.tax_id))
                               OR EXISTS (SELECT 1 FROM declined_instalments n
                                          WHERE n.user_id = t.user_id
                                            AND n.transaction_id = t.id)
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
    // The account that stays would be of another kind (spec 10).
    if synced.kind == "meal_card" {
        return Err(crate::record::meal_card_by_hand_error());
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
    crate::category_rules::move_account(&mut tx, user.id, synced.id, manual.id).await?;
    crate::cards::move_account(&mut tx, user.id, synced.id, manual.id).await?;
    sqlx::query("DELETE FROM accounts WHERE user_id = $1 AND id = $2")
        .bind(user.id)
        .bind(synced.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE accounts SET by_hand = false, connection_id = $3, provider_account_id = $4,
                             uid_sealed = $5, iban = COALESCE(iban, $6), history_start = $7,
                             synced_at = $8, shared = $9
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user.id)
    .bind(manual.id)
    .bind(synced.connection_id)
    .bind(&synced.provider_account_id)
    .bind(uid_sealed)
    .bind(&synced.iban)
    .bind(synced.history_start)
    .bind(synced.synced_at)
    .bind(synced.shared)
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
