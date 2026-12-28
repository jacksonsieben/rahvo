//! Accounts and signing in (issues #4 and #19).
//!
//! | Route | Who | What |
//! |---|---|---|
//! | `GET /api/setup` | anyone | whether the server still needs its first account |
//! | `POST /api/setup` | anyone with the setup code | creates the first account, the admin, and signs in |
//! | `POST /api/sign-up` | anyone, if `RAHVO_SIGN_UP=open` | creates an account and signs in |
//! | `POST /api/session` | anyone | signs in with an email and a password |
//! | `GET /api/oauth/{provider}/start`, `…/callback` | anyone | signs in with Google, GitHub or an OpenID Connect provider ([`oauth`]) |
//! | `DELETE /api/session` | signed in | signs out this device |
//! | `GET /api/me` | signed in | who is signed in |
//! | `PATCH /api/me` | signed in | changes their name |
//! | `PUT /api/me/password` | signed in | changes their password and signs out their other devices |
//! | `POST /api/users` | the admin | adds a person |
//! | `POST /api/me/email/code`, `…/confirm`, `PUT /api/me/email` | signed in | confirms their email ([`confirm`]) |
//! | `GET`, `POST /api/me/tokens`, `DELETE /api/me/tokens/{id}` | signed in | their access tokens, which only read ([`tokens`]) |
//!
//! An account that must confirm its email ([`rahvo_domain::email::must_confirm`])
//! only signs out, reads `GET /api/me` and confirms: every other private route
//! answers 403 `email_unconfirmed` ([`session::require_session`]).
//!
//! A person is a row of `users`; how they sign in is an `identities` row: a
//! password, or an account at a provider. Both end in [`session::start`].
//!
//! Every account comes to exist through [`create_account`], whoever creates
//! it (a provider never does), so what a new account gets (later, a plan or a trial) is added there
//! once. Data hangs off `users.id`, which never changes.

mod confirm;
pub mod oauth;
mod password;
pub mod session;
pub mod setup;
pub mod throttle;
pub mod tokens;

use api_types::{
    Me, NewUser, PasswordChange, ProfileUpdate, SetupRequest, SetupStatus, SignInRequest,
    SignUpRequest, User,
};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
    middleware,
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use rahvo_domain::auth::{check_new_password, initials, normalize_email, normalize_name};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{ApiError, AppState, json::JsonBody};
pub use session::CurrentUser;

/// The throttle's key for setup codes, apart from any email.
const SETUP_KEY: &str = "\u{0}setup";
/// Serializes the creation of the first account (`pg_advisory_xact_lock`).
const SETUP_LOCK: i64 = 0x7261_6876_6f01;

/// The routes anyone may call.
pub(crate) fn public() -> Router<AppState> {
    Router::new()
        .route("/api/setup", get(setup_status).post(create_first_account))
        .route("/api/session", post(sign_in))
        .route("/api/sign-up", post(sign_up))
        .merge(oauth::routes())
}

/// The routes that need a session: [`session::require_session`] answers 401
/// before any of them runs. A new private route goes here.
pub(crate) fn private(state: AppState) -> Router<AppState> {
    let confirmed = Router::new()
        .route("/api/me", axum::routing::patch(update_profile))
        .route("/api/me/password", put(change_password))
        .route("/api/users", post(add_user))
        .merge(tokens::routes())
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            session::require_session,
        ));
    // What an account that must confirm its email may still do.
    let unconfirmed = Router::new()
        .route("/api/session", axum::routing::delete(sign_out))
        .route("/api/me", get(me))
        .route("/api/me/email", put(confirm::change))
        .route("/api/me/email/code", post(confirm::send))
        .route("/api/me/email/confirm", post(confirm::confirm))
        .route_layer(middleware::from_fn_with_state(
            state,
            session::require_any_session,
        ));
    confirmed.merge(unconfirmed)
}

async fn setup_status(State(state): State<AppState>) -> Result<Json<SetupStatus>, ApiError> {
    Ok(Json(SetupStatus {
        needed: setup::needed(&state.pool).await?,
        sign_up_open: state.sign_up_open(),
        providers: state.providers.offered(),
    }))
}

async fn create_first_account(
    State(state): State<AppState>,
    headers: HeaderMap,
    JsonBody(body): JsonBody<SetupRequest>,
) -> Result<Response, ApiError> {
    if !setup::needed(&state.pool).await? {
        return Err(setup_done());
    }
    if let Some(wait) = state.throttle.wait(SETUP_KEY) {
        return Ok(too_many_attempts(wait));
    }
    if !state.setup.matches(&body.code) {
        state.throttle.failed(SETUP_KEY);
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "setup_code_wrong",
            "This is not the setup code in the server's log",
        ));
    }
    let name = normalize_name(&body.name)?;
    let email = normalize_email(&body.email)?;
    check_new_password(&body.password)?;
    let hash = password::hash(body.password).await?;

    let mut tx = state.pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(SETUP_LOCK)
        .execute(&mut *tx)
        .await?;
    let empty: bool = sqlx::query_scalar("SELECT NOT EXISTS (SELECT 1 FROM users)")
        .fetch_one(&mut *tx)
        .await?;
    if !empty {
        return Err(setup_done());
    }
    let email = Email::Given(&email);
    let id = create_account(&mut tx, &name, email, Role::Admin, &hash).await?;
    tx.commit().await?;
    state.setup.clear();
    state.throttle.succeeded(SETUP_KEY);
    tracing::info!("the first account was created; the setup code no longer works");

    signed_in(&state, id, &headers, StatusCode::CREATED).await
}

async fn sign_in(
    State(state): State<AppState>,
    headers: HeaderMap,
    JsonBody(body): JsonBody<SignInRequest>,
) -> Result<Response, ApiError> {
    // A malformed email gets the same answer as a wrong one.
    let email = normalize_email(&body.email).unwrap_or_default();
    if let Some(wait) = state.throttle.wait(&email) {
        return Ok(too_many_attempts(wait));
    }
    let found: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT u.id, i.secret_hash
         FROM users u
         JOIN identities i ON i.user_id = u.id AND i.provider = 'password'
         WHERE u.email = $1",
    )
    .bind(&email)
    .fetch_optional(&state.pool)
    .await?;
    let (id, hash) = found.unzip();
    if !password::verify(body.password, hash).await {
        state.throttle.failed(&email);
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "sign_in_failed",
            "Email or password is wrong",
        ));
    }
    state.throttle.succeeded(&email);
    let id = id.ok_or_else(ApiError::internal)?;
    signed_in(&state, id, &headers, StatusCode::OK).await
}

/// Someone creates their own account, when the server allows it. Never the
/// first one: that needs the setup code, so a fresh server can't be taken.
async fn sign_up(
    State(state): State<AppState>,
    headers: HeaderMap,
    JsonBody(body): JsonBody<SignUpRequest>,
) -> Result<Response, ApiError> {
    // Without email, nobody could confirm theirs: sign-up waits for it.
    if !state.sign_up_open() {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "sign_up_closed",
            "This server does not take new accounts: ask whoever runs it to add you",
        ));
    }
    if setup::needed(&state.pool).await? {
        return Err(ApiError::conflict(
            "setup_needed",
            "This server has no account yet: create the first one with the setup code",
        ));
    }
    let name = normalize_name(&body.name)?;
    let email = normalize_email(&body.email)?;
    check_new_password(&body.password)?;
    let hash = password::hash(body.password).await?;

    let mut tx = state.pool.begin().await?;
    let email = Email::Unconfirmed(&email);
    let id = create_account(&mut tx, &name, email, Role::Member, &hash).await?;
    tx.commit().await?;
    // The code goes at once. If it doesn't, the app offers to send it again.
    if let Err(error) = confirm::send_code(&state, id, confirm::language(&headers)).await {
        tracing::warn!(user = %id, "no code was sent after signing up: {error:?}");
    }
    signed_in(&state, id, &headers, StatusCode::CREATED).await
}

async fn sign_out(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    session::end(&state.pool, user).await?;
    Ok((
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, session::clear_cookie(&headers))],
    )
        .into_response())
}

async fn me(State(state): State<AppState>, user: CurrentUser) -> Result<Json<Me>, ApiError> {
    let signed_in_with = session::signed_in_with(&state.pool, user).await?;
    Ok(Json(load_me(&state, user.id, signed_in_with).await?))
}

async fn update_profile(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<ProfileUpdate>,
) -> Result<Json<Me>, ApiError> {
    let name = normalize_name(&body.name)?;
    let mut db = state.pool.begin().await?;
    sqlx::query("UPDATE users SET name = $2 WHERE id = $1")
        .bind(user.id)
        .bind(&name)
        .execute(&mut *db)
        .await?;
    // Transfers to oneself are found by it too.
    crate::transfers::recompute(&mut db, user.id).await?;
    db.commit().await?;
    me(State(state), user).await
}

/// Takes the current password too, so an unlocked device left alone is not
/// enough to take the account. A wrong one is 403, not 401: the session is fine.
async fn change_password(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<PasswordChange>,
) -> Result<Response, ApiError> {
    check_new_password(&body.new)?;
    // Apart from the email's count, so failures here never delay signing in.
    let key = format!("\u{0}password:{}", user.id);
    if let Some(wait) = state.throttle.wait(&key) {
        return Ok(too_many_attempts(wait));
    }
    let hash: Option<String> = sqlx::query_scalar(
        "SELECT secret_hash FROM identities WHERE user_id = $1 AND provider = 'password'",
    )
    .bind(user.id)
    .fetch_optional(&state.pool)
    .await?;
    if !password::verify(body.current, hash).await {
        state.throttle.failed(&key);
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "password_wrong",
            "The current password is wrong",
        ));
    }
    state.throttle.succeeded(&key);
    let hash = password::hash(body.new).await?;

    let mut tx = state.pool.begin().await?;
    sqlx::query(
        "UPDATE identities SET secret_hash = $2 WHERE user_id = $1 AND provider = 'password'",
    )
    .bind(user.id)
    .bind(hash)
    .execute(&mut *tx)
    .await?;
    session::end_others(&mut tx, user).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn add_user(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<NewUser>,
) -> Result<(StatusCode, Json<User>), ApiError> {
    if !user.is_admin {
        return Err(ApiError::forbidden("Only the admin adds people"));
    }
    let name = normalize_name(&body.name)?;
    let email = normalize_email(&body.email)?;
    check_new_password(&body.password)?;
    let hash = password::hash(body.password).await?;

    let mut tx = state.pool.begin().await?;
    let given = Email::Given(&email);
    let id = create_account(&mut tx, &name, given, Role::Member, &hash).await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(User {
            id,
            name,
            email: Some(email),
            is_admin: false,
        }),
    ))
}

/// What a new account may do on this server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// Runs the server: adds people.
    Admin,
    Member,
}

/// The email of a new account, and whether a provider that confirms it may open
/// the account before the person confirms it with a code (`users.email_trusted`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Email<'a> {
    /// From whoever runs the server: it may.
    Given(&'a str),
    /// Typed by somebody signing up. Until they type the code sent to it, it may
    /// not: the email's owner would end up in a stranger's account.
    Unconfirmed(&'a str),
}

/// A new account: the user and their password, in the caller's transaction.
/// The one way an account comes to exist (setup, the admin, sign-up). An email
/// already taken is 409 `email_taken`.
async fn create_account(
    tx: &mut Transaction<'_, Postgres>,
    name: &str,
    email: Email<'_>,
    role: Role,
    hash: &str,
) -> Result<Uuid, ApiError> {
    let is_admin = role == Role::Admin;
    let (email, email_trusted) = match email {
        Email::Given(email) => (email, true),
        Email::Unconfirmed(email) => (email, false),
    };
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (name, email, is_admin, email_trusted)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(name)
    .bind(email)
    .bind(is_admin)
    .bind(email_trusted)
    .fetch_one(&mut **tx)
    .await
    .map_err(|error| match &error {
        sqlx::Error::Database(db) if db.is_unique_violation() => {
            ApiError::conflict("email_taken", "Someone on this server has this email")
        }
        _ => error.into(),
    })?;
    sqlx::query(
        "INSERT INTO identities (user_id, provider, subject, secret_hash)
         VALUES ($1, 'password', $1::text, $2)",
    )
    .bind(id)
    .bind(hash)
    .execute(&mut **tx)
    .await?;
    Ok(id)
}

async fn load_me(
    state: &AppState,
    user_id: Uuid,
    signed_in_with: Option<String>,
) -> Result<Me, ApiError> {
    let (id, name, email, is_admin): (Uuid, String, Option<String>, bool) =
        sqlx::query_as("SELECT id, name, email, is_admin FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_one(&state.pool)
            .await?;
    Ok(Me {
        id,
        initials: initials(&name),
        name,
        email,
        is_admin,
        signed_in_with,
        email_confirmation: confirm::confirmation(state, user_id).await?,
    })
}

/// Starts a session after a password: the user as the body, the cookie in `Set-Cookie`, or for
/// one of Rahvo's apps that asks for it the token in [`session::TOKEN_HEADER`].
async fn signed_in(
    state: &AppState,
    user_id: Uuid,
    headers: &HeaderMap,
    status: StatusCode,
) -> Result<Response, ApiError> {
    let token = session::start(&state.pool, user_id, None).await?;
    let me = load_me(state, user_id, None).await?;
    let header = if session::wants_token(headers) {
        (
            HeaderName::from_static(session::TOKEN_HEADER),
            HeaderValue::from_str(&token).expect("a URL-safe token is a valid header"),
        )
    } else {
        (header::SET_COOKIE, session::set_cookie(&token, headers))
    };
    Ok((status, [header], Json(me)).into_response())
}

fn setup_done() -> ApiError {
    ApiError::conflict(
        "setup_done",
        "This server already has its first account: sign in",
    )
}

/// 429 with `Retry-After`, in whole seconds rounded up.
fn too_many_attempts(wait: std::time::Duration) -> Response {
    let seconds = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
    (
        [(header::RETRY_AFTER, seconds.to_string())],
        ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "too_many_attempts",
            format!("Too many tries: wait {seconds} s and try again"),
        ),
    )
        .into_response()
}
