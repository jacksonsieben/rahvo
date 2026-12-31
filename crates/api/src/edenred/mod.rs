//! An Edenred meal card (spec 10): connecting it in three steps, what is kept
//! of it, and removing it.
//!
//! | Route | What |
//! |---|---|
//! | `POST /api/edenred/setup` | step 1: the e-mail and password; Edenred e-mails a code |
//! | `POST /api/edenred/setup/{id}/resend` | step 1 again, for a new code, with what step 1 had |
//! | `POST /api/edenred/setup/{id}/code` | step 2: the code |
//! | `POST /api/edenred/setup/{id}/pin` | step 3: the PIN; then the connection and an account per meal card |
//! | `DELETE /api/edenred/setup/{id}` | ends the setup |
//! | `DELETE /api/edenred/connections/{id}` | erases what signs it in; the accounts and their history stay |
//!
//! A connection signs in again with the same three steps: step 1 says which one
//! it renews. `GET /api/connections`, "Sync now" and the list of syncs are the
//! ones banks have ([`crate::connections`], [`crate::sync`]). [`sync`] reads the
//! cards.
//!
//! A setup lives in memory only, for [`SETUP_MINUTES`] from step 1: Edenred's
//! cookies, the e-mail, the password, the `challengeId` and step 2's token.
//! Nothing of it is written or logged. Each person has at most one, and nobody
//! else finds it. What the connection keeps is the e-mail, to fill in the form
//! when it must sign in again, and, sealed, the `rememberMeToken` and the PIN.
//!
//! The connector is off unless whoever runs the server turns it on
//! (`RAHVO_EDENRED_ENABLED`), and it needs the master key.

mod client;
pub mod sync;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use api_types::edenred as api;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{delete, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use rahvo_domain::edenred::{self as domain, SETUP_MINUTES};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};
use uuid::Uuid;

pub use client::{
    APP_VERSION, BASE, Card, CardMovements, EdenredApi, Error, ErrorKind, Jar, PinSignIn, Refusal,
    Secret, query,
};

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    background::Background,
    https,
    json::{JsonBody, PathParam},
    sync::{Trigger, no_connection},
    vault::{ACCOUNT_UID, EDENRED_PIN, EDENRED_REMEMBER_TOKEN, Vault, VaultError},
};

/// What the connection is called.
pub const INSTITUTION: &str = "Edenred";
/// The currency of every Edenred card in Portugal.
const CURRENCY: &str = "EUR";
/// The longest e-mail, password, code or PIN taken: more is no sign-in.
const LONGEST: usize = 512;

/// What tells the time: another one, in tests.
type Clock = Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>;

/// What connecting and reading Edenred cards needs: the vault that seals what
/// signs them in, the API, and the setups that run now.
pub struct Edenred {
    vault: Vault,
    api: EdenredApi,
    /// How long a sync waits before it tries a failed call again.
    retry_delays: Vec<Duration>,
    /// What a sync takes for now: Edenred is in maintenance at night.
    clock: Clock,
    background: Background,
    /// How long a setup lasts from step 1.
    life: Duration,
    /// One setup per person, by their id.
    setups: Mutex<HashMap<Uuid, Slot>>,
}

/// A person's setup. Its session is locked while a call to Edenred runs, so
/// two steps of it never run at once.
struct Slot {
    id: Uuid,
    ends: Instant,
    ends_at: DateTime<Utc>,
    session: Arc<AsyncMutex<Session>>,
}

/// What the steps after the first need. Never stored, never logged.
struct Session {
    jar: Jar,
    email: String,
    password: Secret,
    challenge: Secret,
    /// Step 2's, once it passed.
    token: Option<Secret>,
    /// The connection that signs in again, if this isn't a new one.
    renews: Option<Uuid>,
}

impl Edenred {
    pub fn new(vault: Vault) -> Self {
        Self {
            vault,
            api: EdenredApi::at(https::Client::default(), BASE.to_owned()),
            retry_delays: rahvo_domain::sync::RETRY_SECONDS
                .iter()
                .map(|&seconds| Duration::from_secs(seconds))
                .collect(),
            clock: Arc::new(Utc::now),
            background: Background::default(),
            life: Duration::from_secs(SETUP_MINUTES.unsigned_abs() * 60),
            setups: Mutex::default(),
        }
    }

    /// Calls `{url}` instead of Edenred: a stand-in, in tests and the preview.
    pub fn with_url(mut self, url: Option<String>) -> Self {
        if let Some(url) = url {
            self.api = EdenredApi::at(https::Client::default(), url);
        }
        self
    }

    /// Another life for a setup than [`SETUP_MINUTES`]: a short one, in tests.
    pub fn with_setup_life(mut self, life: Duration) -> Self {
        self.life = life;
        self
    }

    /// Other waits between tries: none, in tests.
    pub fn with_retry_delays(mut self, delays: Vec<Duration>) -> Self {
        self.retry_delays = delays;
        self
    }

    /// Another time than the real one for the syncs, in tests.
    pub fn with_clock(mut self, clock: impl Fn() -> DateTime<Utc> + Send + Sync + 'static) -> Self {
        self.clock = Arc::new(clock);
        self
    }

    /// Waits until no sync runs in the background: for tests.
    pub async fn settled(&self) {
        self.background.settled().await;
    }

    /// Now, for the syncs.
    pub(crate) fn now(&self) -> DateTime<Utc> {
        (self.clock)()
    }

    /// Runs a sync in the background.
    fn start(self: &Arc<Self>, pool: &PgPool, user_id: Uuid, id: Uuid, trigger: Trigger) {
        let (service, pool) = (self.clone(), pool.clone());
        self.background.spawn(async move {
            if let Err(error) = sync::run(&pool, &service, user_id, id, trigger).await {
                tracing::warn!("an Edenred sync failed: {}", error.code());
            }
        });
    }

    /// When a setup that starts now ends.
    fn ends_at(&self) -> DateTime<Utc> {
        Utc::now() + chrono::TimeDelta::from_std(self.life).unwrap_or_default()
    }

    /// Starts a person's setup, in place of the one they had.
    fn begin(&self, user_id: Uuid, session: Session) -> (Uuid, DateTime<Utc>) {
        let mut bytes = [0u8; 16];
        OsRng.fill_bytes(&mut bytes);
        let id = uuid::Builder::from_random_bytes(bytes).into_uuid();
        let ends_at = self.ends_at();
        let mut setups = self.setups.lock().expect("not poisoned");
        let now = Instant::now();
        setups.retain(|_, slot| slot.ends > now);
        setups.insert(
            user_id,
            Slot {
                id,
                ends: now + self.life,
                ends_at,
                session: Arc::new(AsyncMutex::new(session)),
            },
        );
        (id, ends_at)
    }

    /// The person's setup `id`, locked for one step, and when it ends.
    fn take(
        &self,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<(OwnedMutexGuard<Session>, DateTime<Utc>), ApiError> {
        let mut setups = self.setups.lock().expect("not poisoned");
        let now = Instant::now();
        setups.retain(|_, slot| slot.ends > now);
        let slot = setups
            .get(&user_id)
            .filter(|slot| slot.id == id)
            .ok_or_else(not_found)?;
        let session = slot.session.clone().try_lock_owned().map_err(|_| {
            ApiError::conflict(
                "edenred_setup_busy",
                "A step of this setup is running already",
            )
        })?;
        Ok((session, slot.ends_at))
    }

    /// Ends the person's setup `id`, if it is still theirs.
    fn end(&self, user_id: Uuid, id: Uuid) -> bool {
        let mut setups = self.setups.lock().expect("not poisoned");
        if setups.get(&user_id).is_some_and(|slot| slot.id == id) {
            setups.remove(&user_id);
            true
        } else {
            false
        }
    }

    /// Moves when the setup ends, after step 1 ran again.
    fn renew(&self, user_id: Uuid, id: Uuid) -> DateTime<Utc> {
        let ends_at = self.ends_at();
        let mut setups = self.setups.lock().expect("not poisoned");
        if let Some(slot) = setups.get_mut(&user_id).filter(|slot| slot.id == id) {
            slot.ends = Instant::now() + self.life;
            slot.ends_at = ends_at;
        }
        ends_at
    }
}

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/edenred/setup", post(start))
        .route("/api/edenred/setup/{id}", delete(cancel))
        .route("/api/edenred/setup/{id}/resend", post(resend))
        .route("/api/edenred/setup/{id}/code", post(code))
        .route("/api/edenred/setup/{id}/pin", post(pin))
        .route("/api/edenred/connections/{id}", delete(remove))
}

pub(crate) fn service(state: &AppState) -> Result<&Arc<Edenred>, ApiError> {
    state.edenred.as_ref().ok_or_else(|| {
        ApiError::conflict(
            "edenred_off",
            "Edenred isn't turned on on this server (RAHVO_EDENRED_ENABLED, with a master key)",
        )
    })
}

/* ------------------------------------------------------------- answers */

fn refused(code: &'static str, message: &str) -> ApiError {
    ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, code, message)
}

fn not_found() -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        "setup_not_found",
        "This sign-in expired. Start again",
    )
}

fn credentials_refused() -> ApiError {
    refused(
        "edenred_credentials",
        "Edenred didn't accept this e-mail and password",
    )
}

/// What every step answers when Edenred fails in a way that isn't the step's.
fn failed(error: &Error) -> ApiError {
    match error.kind {
        ErrorKind::Unavailable | ErrorKind::Maintenance => {
            tracing::info!("an Edenred setup step: {error}");
            ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "edenred_unavailable",
                "Edenred is unavailable or in maintenance (usually 01:00–07:00). Try again later",
            )
        }
        ErrorKind::Refused(Refusal::Locked) => {
            tracing::info!("an Edenred setup step: {error}");
            refused(
                "edenred_locked",
                "Edenred has blocked sign-in for now. Unblock it in the Edenred app or site, then try again",
            )
        }
        ErrorKind::Refused(_) | ErrorKind::Changed => {
            tracing::warn!("an Edenred setup step got an answer Rahvo doesn't know: {error}");
            ApiError::new(
                StatusCode::BAD_GATEWAY,
                "edenred_changed",
                "Edenred answered something Rahvo doesn't know. The app may have changed",
            )
        }
    }
}

/// An input that can't be a sign-in, whatever Edenred says.
fn usable(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty() && value.len() <= LONGEST && !value.chars().any(char::is_control))
        .then_some(value)
}

/* --------------------------------------------------------------- step 1 */

/// Step 1, for a new setup and for a new code: answers the `challengeId`.
async fn sign_in(
    service: &Edenred,
    jar: &mut Jar,
    email: &str,
    password: &Secret,
) -> Result<Secret, ApiError> {
    service
        .api
        .sign_in(jar, email, password)
        .await
        .map_err(|error| match error.kind {
            ErrorKind::Refused(Refusal::Wrong | Refusal::Expired) => credentials_refused(),
            _ => failed(&error),
        })
}

async fn start(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<api::NewEdenredSetup>,
) -> Result<Json<api::EdenredSetupStarted>, ApiError> {
    let service = service(&state)?;
    let email = usable(&body.email)
        .filter(|email| email.contains('@'))
        .ok_or_else(credentials_refused)?
        .to_owned();
    // A password is sent as it was typed, spaces and all.
    if body.password.is_empty() || body.password.len() > LONGEST {
        return Err(credentials_refused());
    }
    let password = Secret::new(body.password);
    if let Some(id) = body.connection_id {
        let there: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM connections
                            WHERE user_id = $1 AND id = $2 AND provider = 'edenred'
                              AND removed_at IS NULL)",
        )
        .bind(user.id)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
        if !there {
            return Err(no_connection());
        }
    }
    let mut jar = Jar::default();
    let challenge = sign_in(service, &mut jar, &email, &password).await?;
    let sent_to = domain::mask_email(&email);
    let (setup_id, expires_at) = service.begin(
        user.id,
        Session {
            jar,
            email,
            password,
            challenge,
            token: None,
            renews: body.connection_id,
        },
    );
    Ok(Json(api::EdenredSetupStarted {
        setup_id,
        sent_to,
        expires_at,
    }))
}

async fn resend(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<Json<api::EdenredSetupStarted>, ApiError> {
    let service = service(&state)?;
    let (mut session, _) = service.take(user.id, id)?;
    // A new cookie session: the old one may be what Edenred lost.
    let mut jar = Jar::default();
    let challenge = match sign_in(service, &mut jar, &session.email, &session.password).await {
        Ok(challenge) => challenge,
        Err(error) => {
            service.end(user.id, id);
            return Err(error);
        }
    };
    session.jar = jar;
    session.challenge = challenge;
    session.token = None;
    let expires_at = service.renew(user.id, id);
    Ok(Json(api::EdenredSetupStarted {
        setup_id: id,
        sent_to: domain::mask_email(&session.email),
        expires_at,
    }))
}

async fn cancel(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    let service = service(&state)?;
    if service.end(user.id, id) {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(not_found())
    }
}

/* --------------------------------------------------------------- step 2 */

async fn code(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::EdenredCode>,
) -> Result<Json<api::EdenredSetupStarted>, ApiError> {
    let service = service(&state)?;
    let wrong_code = || {
        refused(
            "edenred_code",
            "Wrong code. Check the latest Edenred e-mail",
        )
    };
    // `123 456` is the code `123456`.
    let typed: String = body.code.chars().filter(|c| !c.is_whitespace()).collect();
    let typed = usable(&typed).ok_or_else(wrong_code)?.to_owned();
    let (mut session, expires_at) = service.take(user.id, id)?;
    let Session {
        jar,
        email,
        password,
        challenge,
        ..
    } = &mut *session;
    let answer = service
        .api
        .confirm(jar, email, password, challenge, &Secret::new(typed))
        .await;
    match answer {
        Ok(token) => {
            session.token = Some(token);
            Ok(Json(api::EdenredSetupStarted {
                setup_id: id,
                sent_to: domain::mask_email(&session.email),
                expires_at,
            }))
        }
        // Step 1's session is gone at Edenred's: 409, or 500.
        Err(error) if matches!(error.status, Some(409 | 500)) => {
            tracing::info!("an Edenred setup step: {error}");
            service.end(user.id, id);
            Err(ApiError::conflict(
                "edenred_setup_lost",
                "The sign-in expired at Edenred. Start again",
            ))
        }
        // The person can type it again, or ask for another.
        Err(Error {
            kind: ErrorKind::Refused(Refusal::Wrong),
            ..
        }) => Err(wrong_code()),
        Err(Error {
            kind: ErrorKind::Refused(Refusal::Expired),
            ..
        }) => Err(refused(
            "edenred_code_expired",
            "This code has expired. Send a new one",
        )),
        Err(error) => {
            // Unavailable: the session stays, to try again in a moment.
            if !matches!(error.kind, ErrorKind::Unavailable | ErrorKind::Maintenance) {
                service.end(user.id, id);
            }
            Err(failed(&error))
        }
    }
}

/* --------------------------------------------------------------- step 3 */

async fn pin(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::EdenredPin>,
) -> Result<(StatusCode, Json<api::EdenredConnected>), ApiError> {
    let service = service(&state)?;
    let wrong_pin = || refused("edenred_pin", "Edenred didn't accept this PIN");
    let pin = Secret::new(usable(&body.pin).ok_or_else(wrong_pin)?);
    let (mut session, _) = service.take(user.id, id)?;
    let Some(token) = session.token.clone() else {
        return Err(ApiError::conflict(
            "edenred_code_first",
            "Type the code from the Edenred e-mail first",
        ));
    };
    let email = session.email.clone();
    let renews = session.renews;
    let ends = |error: ApiError| {
        service.end(user.id, id);
        error
    };
    let pin_error = |error: Error| match error.kind {
        ErrorKind::Refused(Refusal::Wrong | Refusal::Expired) => wrong_pin(),
        _ => failed(&error),
    };

    // Checked end to end before anything is kept.
    let jar = &mut session.jar;
    let remember = service
        .api
        .remember(jar, &token, &email, &pin)
        .await
        .map_err(pin_error)?;
    let token = match service
        .api
        .sign_in_with_pin(jar, &remember, &pin)
        .await
        .map_err(pin_error)?
    {
        PinSignIn::Token(token) => token,
        PinSignIn::Challenge => {
            tracing::info!("an Edenred setup: signing in with the PIN asked for a code");
            return Err(ends(refused(
                "edenred_pin_challenge",
                "Edenred asked for another code instead of signing in. Start again",
            )));
        }
    };
    let cards = service
        .api
        .cards(jar, &token)
        .await
        .map_err(|error| failed(&error))?;
    let (meal, other): (Vec<Card>, Vec<Card>) = cards
        .into_iter()
        .partition(|card| domain::is_meal_card(&card.product_type));
    if meal.is_empty() {
        return Err(ends(refused(
            "edenred_no_card",
            "This Edenred login has no meal card",
        )));
    }

    let login = Login {
        email,
        remember,
        pin,
    };
    let mut tx = state.pool.begin().await?;
    let Some(saved) = save(service, &mut tx, user.id, &login, &meal, renews).await? else {
        return Err(ends(ApiError::conflict(
            "edenred_other_login",
            "This is another Edenred login: it has none of this connection's cards",
        )));
    };
    tx.commit().await?;
    drop(session);
    service.end(user.id, id);
    tracing::info!(
        "an Edenred login is connected, with {} meal card(s)",
        saved.accounts.len()
    );
    let trigger = if saved.renewed {
        Trigger::Renewal
    } else {
        Trigger::First
    };
    service.start(&state.pool, user.id, saved.connection_id, trigger);
    let unsupported = other
        .iter()
        .map(|card| api::EdenredOtherCard {
            product: card.product.clone(),
            number_end: domain::number_end(&card.number).unwrap_or_default(),
        })
        .collect();
    Ok((
        StatusCode::CREATED,
        Json(api::EdenredConnected {
            connection_id: saved.connection_id,
            accounts: saved.accounts,
            unsupported,
        }),
    ))
}

/// What finds a card again: a hash of its id, which is itself kept sealed.
fn provider_account_id(card: &Card) -> String {
    let text = domain::card_identity(card.id.expose());
    format!(
        "edenred:{}",
        URL_SAFE_NO_PAD.encode(Sha256::digest(text.as_bytes()))
    )
}

/// What signs a connection in from now on.
struct Login {
    email: String,
    remember: Secret,
    pin: Secret,
}

struct Saved {
    connection_id: Uuid,
    /// The connection was there already, and signed in again.
    renewed: bool,
    accounts: Vec<api::EdenredCardAccount>,
}

/// An account of a card, from this connection or another.
#[derive(sqlx::FromRow)]
struct Known {
    id: Uuid,
    name: String,
    provider_account_id: String,
    connection_id: Option<Uuid>,
    provider: Option<String>,
}

/// The accounts the user has of these cards.
async fn known_accounts(
    db: &mut PgConnection,
    user_id: Uuid,
    provider_ids: &[String],
) -> Result<Vec<Known>, sqlx::Error> {
    sqlx::query_as(
        "SELECT a.id, a.name, a.provider_account_id, a.connection_id, c.provider
         FROM accounts a
         LEFT JOIN connections c ON c.id = a.connection_id AND c.user_id = a.user_id
         WHERE a.user_id = $1 AND a.provider_account_id = ANY($2)
         ORDER BY a.created_at, a.id",
    )
    .bind(user_id)
    .bind(provider_ids)
    .fetch_all(db)
    .await
}

/// Writes the connection and an account per meal card. A card connected
/// before keeps its account, and its connection signs in again with what the
/// setup gave. `None` when it had to be the connection `renews` and none of the
/// cards is one of it: nothing is written.
async fn save(
    service: &Edenred,
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    login: &Login,
    cards: &[Card],
    renews: Option<Uuid>,
) -> Result<Option<Saved>, ApiError> {
    // One at a time: the same setup finished twice connects once.
    crate::transfers::lock(tx, user_id).await?;
    let ids: Vec<String> = cards.iter().map(provider_account_id).collect();
    let known = known_accounts(tx, user_id, &ids).await?;
    if renews.is_some() && !known.iter().any(|known| known.connection_id == renews) {
        return Ok(None);
    }
    let renews = renews.or_else(|| {
        known
            .iter()
            .filter(|known| known.provider.as_deref() == Some("edenred"))
            .find_map(|known| known.connection_id)
    });

    let connection_id = match renews {
        Some(id) => {
            sqlx::query(
                "UPDATE connections
                 SET status = 'active', failing_since = NULL, last_error = NULL,
                     snoozed_until = NULL, ended_at = NULL, removed_at = NULL
                 WHERE user_id = $1 AND id = $2",
            )
            .bind(user_id)
            .bind(id)
            .execute(&mut **tx)
            .await?;
            id
        }
        None => {
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO connections (user_id, provider, institution)
                 VALUES ($1, 'edenred', $2) RETURNING id",
            )
            .bind(user_id)
            .bind(INSTITUTION)
            .fetch_one(&mut **tx)
            .await?
        }
    };
    let remember_sealed = seal(
        service,
        tx,
        EDENRED_REMEMBER_TOKEN.of(connection_id),
        &login.remember,
    )
    .await?;
    let pin_sealed = seal(service, tx, EDENRED_PIN.of(connection_id), &login.pin).await?;
    sqlx::query(
        "INSERT INTO edenred_connections (id, user_id, email, remember_token_sealed, pin_sealed)
         VALUES ($2, $1, $3, $4, $5)
         ON CONFLICT (id) DO UPDATE
         SET email = EXCLUDED.email, remember_token_sealed = EXCLUDED.remember_token_sealed,
             pin_sealed = EXCLUDED.pin_sealed, signed_in_at = now(),
             maintenance_since = NULL, changed_runs = 0
         WHERE edenred_connections.user_id = EXCLUDED.user_id",
    )
    .bind(user_id)
    .bind(connection_id)
    .bind(&login.email)
    .bind(remember_sealed)
    .bind(pin_sealed)
    .execute(&mut **tx)
    .await?;

    let mut accounts = Vec::with_capacity(cards.len());
    for (card, provider_id) in cards.iter().zip(&ids) {
        let account = known
            .iter()
            .find(|known| &known.provider_account_id == provider_id);
        accounts.push(match account {
            Some(known) => {
                sqlx::query(
                    "UPDATE accounts SET connection_id = $3, shared = true
                     WHERE user_id = $1 AND id = $2",
                )
                .bind(user_id)
                .bind(known.id)
                .bind(connection_id)
                .execute(&mut **tx)
                .await?;
                seal_card(service, tx, user_id, known.id, card).await?;
                api::EdenredCardAccount {
                    id: known.id,
                    name: known.name.clone(),
                    existing: true,
                }
            }
            None => add_account(service, tx, user_id, connection_id, card, provider_id).await?,
        });
    }
    Ok(Some(Saved {
        connection_id,
        renewed: renews.is_some(),
        accounts,
    }))
}

/// Makes the account of a card Rahvo didn't have.
async fn add_account(
    service: &Edenred,
    db: &mut PgConnection,
    user_id: Uuid,
    connection_id: Uuid,
    card: &Card,
    provider_id: &str,
) -> Result<api::EdenredCardAccount, ApiError> {
    let name = domain::account_name(&card.number);
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO accounts (user_id, name, kind, currency, by_hand,
                               connection_id, provider_account_id)
         VALUES ($1, $2, 'meal_card', $3, false, $4, $5) RETURNING id",
    )
    .bind(user_id)
    .bind(&name)
    .bind(CURRENCY)
    .bind(connection_id)
    .bind(provider_id)
    .fetch_one(&mut *db)
    .await?;
    seal_card(service, db, user_id, id, card).await?;
    Ok(api::EdenredCardAccount {
        id,
        name,
        existing: false,
    })
}

/// Keeps a card's id with its account, encrypted.
async fn seal_card(
    service: &Edenred,
    db: &mut PgConnection,
    user_id: Uuid,
    account_id: Uuid,
    card: &Card,
) -> Result<(), ApiError> {
    let uid = seal(service, db, ACCOUNT_UID.of(account_id), &card.id).await?;
    sqlx::query("UPDATE accounts SET uid_sealed = $3 WHERE user_id = $1 AND id = $2")
        .bind(user_id)
        .bind(account_id)
        .bind(uid)
        .execute(db)
        .await?;
    Ok(())
}

/* --------------------------------------------------------------- remove */

/// Erases the token, the PIN and the e-mail. The connection is no longer listed;
/// what it brought stays. A sync that runs now stores nothing more.
async fn remove(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    crate::transfers::lock(&mut tx, user.id).await?;
    let erased = sqlx::query("DELETE FROM edenred_connections WHERE user_id = $1 AND id = $2")
        .bind(user.id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if erased.rows_affected() == 0 {
        return Err(no_connection());
    }
    sqlx::query(
        "UPDATE connections
         SET status = 'revoked', removed_at = now(), failing_since = NULL, last_error = NULL
         WHERE user_id = $1 AND id = $2 AND provider = 'edenred'",
    )
    .bind(user.id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    // What opens the cards goes too.
    sqlx::query("UPDATE accounts SET uid_sealed = NULL WHERE user_id = $1 AND connection_id = $2")
        .bind(user.id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    // Nothing will arrive in its accounts any more.
    crate::transfers::recompute(&mut tx, user.id).await?;
    tx.commit().await?;
    tracing::info!("an Edenred connection is removed");
    Ok(StatusCode::NO_CONTENT)
}

/* ---------------------------------------------------------------- vault */

async fn seal(
    service: &Edenred,
    db: &mut PgConnection,
    place: crate::vault::Place,
    secret: &Secret,
) -> Result<Vec<u8>, ApiError> {
    service
        .vault
        .seal(db, place, secret.expose().as_bytes())
        .await
        .map_err(vault_error)
}

fn vault_error(error: VaultError) -> ApiError {
    tracing::error!("cannot encrypt what signs an Edenred card in: {error}");
    ApiError::internal()
}
