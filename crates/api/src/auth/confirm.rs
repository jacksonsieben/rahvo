//! Confirming an account's email (issue #98): Rahvo sends a six-digit code to
//! it, and the person types it in the app.
//!
//! | Route | What |
//! |---|---|
//! | `POST /api/me/email/code` | sends a code to the account's email (again) |
//! | `POST /api/me/email/confirm` | takes the code; the email is confirmed |
//! | `PUT /api/me/email` | corrects an email typed wrong, and sends a code to it |
//!
//! They are behind [`session::require_any_session`], so an account that must
//! confirm reaches them. The rules (who must confirm, how long a code works,
//! the message) are [`rahvo_domain::email`]'s.

use api_types::{EmailChange, EmailCode, EmailConfirmation, Me};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use rahvo_domain::{
    auth::normalize_email,
    email::{
        self, CODE_TRIES, Checked, Language, Pending, canonical_code, check_code, code_expires,
        confirmation_code, confirmation_message, must_confirm, resend_wait,
    },
};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use super::{CurrentUser, session, too_many_attempts};
use crate::{ApiError, AppState, json::JsonBody, mail::Mailer};

/// The account's email and whether it is done, as the rules need them.
#[derive(sqlx::FromRow)]
struct Account {
    name: String,
    email: Option<String>,
    confirmed: bool,
    email_trusted: bool,
}

async fn account(pool: &PgPool, user_id: Uuid) -> Result<Account, sqlx::Error> {
    sqlx::query_as(
        "SELECT name, email, email_confirmed_at IS NOT NULL AS confirmed, email_trusted
         FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
}

/// The code last sent to the account, with the database's clock.
#[derive(sqlx::FromRow)]
struct Sent {
    email: String,
    code_hash: Vec<u8>,
    sent_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    tries: i32,
    now: DateTime<Utc>,
}

const SENT: &str = "SELECT email, code_hash, sent_at, expires_at, tries, now() AS now
                    FROM email_codes WHERE user_id = $1";

/// Where confirming stands, for [`Me`]; `None` when the account needs nothing.
pub(super) async fn confirmation(
    state: &AppState,
    user_id: Uuid,
) -> Result<Option<EmailConfirmation>, sqlx::Error> {
    let account = account(&state.pool, user_id).await?;
    let can_send = state.mail.is_some();
    let contact = state.mail.as_ref().and_then(Mailer::contact);
    if !must_confirm(
        account.email.is_some(),
        account.confirmed,
        account.email_trusted,
        can_send,
    ) {
        return Ok(None);
    }
    let sent: Option<Sent> = sqlx::query_as(SENT)
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await?;
    Ok(Some(match sent {
        Some(sent) => EmailConfirmation {
            can_send,
            code_sent: Some(&sent.email) == account.email.as_ref()
                && sent.now < sent.expires_at
                && sent.tries < CODE_TRIES,
            resend_in_seconds: resend_wait(sent.sent_at, sent.now),
            contact,
        },
        None => EmailConfirmation {
            can_send,
            code_sent: false,
            resend_in_seconds: 0,
            contact,
        },
    }))
}

/// `POST /api/me/email/code`.
pub(super) async fn send(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if let Some(waiting) = send_code(&state, user.id, language(&headers)).await? {
        return Ok(waiting);
    }
    Ok(Json(me(&state, user).await?).into_response())
}

/// `POST /api/me/email/confirm`. Wrong codes count against it and against the
/// account ([`crate::auth::throttle`]), so guessing takes longer than a code
/// lives.
pub(super) async fn confirm(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<EmailCode>,
) -> Result<Response, ApiError> {
    let key = format!("\u{0}email:{}", user.id);
    if let Some(wait) = state.throttle.wait(&key) {
        return Ok(too_many_attempts(wait));
    }
    let mut tx = state.pool.begin().await?;
    let (email, confirmed): (Option<String>, bool) = sqlx::query_as(
        "SELECT email, email_confirmed_at IS NOT NULL FROM users WHERE id = $1 FOR UPDATE",
    )
    .bind(user.id)
    .fetch_one(&mut *tx)
    .await?;
    if confirmed || email.is_none() {
        return Err(nothing_to_confirm());
    }
    let sent: Option<Sent> = sqlx::query_as(&format!("{SENT} FOR UPDATE"))
        .bind(user.id)
        .fetch_optional(&mut *tx)
        .await?;
    // A code sent to an email since corrected confirms nothing.
    let sent = sent.filter(|sent| Some(&sent.email) == email.as_ref());
    let now = sent.as_ref().map_or_else(Utc::now, |sent| sent.now);
    let matches = sent
        .as_ref()
        .is_some_and(|sent| sent.code_hash == code_hash(user.id, &canonical_code(&body.code)));
    let pending = sent.as_ref().map(|sent| Pending {
        expires_at: sent.expires_at,
        tries: sent.tries,
    });
    match check_code(pending, matches, now) {
        Checked::Right => {
            sqlx::query("UPDATE users SET email_confirmed_at = now() WHERE id = $1")
                .bind(user.id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM email_codes WHERE user_id = $1")
                .bind(user.id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            state.throttle.succeeded(&key);
            tracing::info!(user = %user.id, "an account confirmed its email");
            Ok(Json(me(&state, user).await?).into_response())
        }
        Checked::Wrong { tries_left } => {
            sqlx::query("UPDATE email_codes SET tries = tries + 1 WHERE user_id = $1")
                .bind(user.id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            state.throttle.failed(&key);
            Err(if tries_left > 0 {
                ApiError::new(
                    StatusCode::BAD_REQUEST,
                    "code_wrong",
                    format!("This is not the code: {tries_left} more tries"),
                )
            } else {
                code_expired()
            })
        }
        Checked::NoCode => Err(code_expired()),
    }
}

/// `PUT /api/me/email`: only while the email isn't confirmed, so a confirmed
/// account's email never changes unseen.
pub(super) async fn change(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    JsonBody(body): JsonBody<EmailChange>,
) -> Result<Response, ApiError> {
    if !user.must_confirm_email {
        return Err(nothing_to_confirm());
    }
    if state.mail.is_none() {
        return Err(mail_unavailable());
    }
    let email = normalize_email(&body.email)?;
    if let Some(wait) = cooldown(&state.pool, user.id).await? {
        return Ok(wait);
    }
    // Typed by the person, so not one whoever runs the server gave: a provider
    // opens the account by it only once it is confirmed.
    sqlx::query(
        "UPDATE users SET email = $2, email_trusted = false, email_confirmed_at = NULL
         WHERE id = $1",
    )
    .bind(user.id)
    .bind(&email)
    .execute(&state.pool)
    .await
    .map_err(|error| match &error {
        sqlx::Error::Database(db) if db.is_unique_violation() => {
            ApiError::conflict("email_taken", "Someone on this server has this email")
        }
        _ => error.into(),
    })?;
    if let Some(waiting) = send_code(&state, user.id, language(&headers)).await? {
        return Ok(waiting);
    }
    Ok(Json(me(&state, user).await?).into_response())
}

/// Sends a new code to the account's email, unless one went less than a
/// minute ago: then the 429 to answer.
pub(super) async fn send_code(
    state: &AppState,
    user_id: Uuid,
    language: Language,
) -> Result<Option<Response>, ApiError> {
    let account = account(&state.pool, user_id).await?;
    let Some(to) = account.email.filter(|_| !account.confirmed) else {
        return Err(nothing_to_confirm());
    };
    let mailer = state.mail.as_ref().ok_or_else(mail_unavailable)?;

    let code = confirmation_code(OsRng.next_u32());
    let hash = code_hash(user_id, &code);
    // One request at a time gets past the minute: the row only changes when
    // the last code is that old.
    let sent: Option<DateTime<Utc>> = sqlx::query_scalar(
        "INSERT INTO email_codes AS c (user_id, email, code_hash, sent_at, expires_at)
         VALUES ($1, $2, $3, now(), $4)
         ON CONFLICT (user_id) DO UPDATE
             SET email = $2, code_hash = $3, sent_at = now(), expires_at = $4, tries = 0
             WHERE c.sent_at <= now() - make_interval(secs => $5)
         RETURNING sent_at",
    )
    .bind(user_id)
    .bind(&to)
    .bind(&hash)
    .bind(code_expires(Utc::now()))
    .bind(email::RESEND_SECONDS as f64)
    .fetch_optional(&state.pool)
    .await?;
    if sent.is_none() {
        return Ok(Some(cooldown(&state.pool, user_id).await?.unwrap_or_else(
            || too_many_attempts(std::time::Duration::from_secs(1)),
        )));
    }

    let contact = mailer.contact();
    let message = confirmation_message(language, &account.name, &code, contact.as_deref());
    if let Err(error) = mailer.send(&to, &message).await {
        tracing::error!(user = %user_id, "the confirmation email was not sent: {error}");
        // Nobody has this code: the next try needn't wait.
        sqlx::query("DELETE FROM email_codes WHERE user_id = $1 AND code_hash = $2")
            .bind(user_id)
            .bind(&hash)
            .execute(&state.pool)
            .await?;
        return Err(ApiError::new(
            StatusCode::BAD_GATEWAY,
            "mail_failed",
            "The email could not be sent: try again in a moment",
        ));
    }
    tracing::info!(user = %user_id, "a confirmation code was sent");
    Ok(None)
}

/// 429 with `Retry-After` while the last code is under a minute old.
async fn cooldown(pool: &PgPool, user_id: Uuid) -> Result<Option<Response>, sqlx::Error> {
    let sent: Option<Sent> = sqlx::query_as(SENT)
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
    Ok(sent.and_then(|sent| {
        let seconds = resend_wait(sent.sent_at, sent.now);
        (seconds > 0).then(|| code_wait(seconds))
    }))
}

fn code_wait(seconds: u32) -> Response {
    (
        [(header::RETRY_AFTER, seconds.to_string())],
        ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "code_recently_sent",
            format!("A code was just sent: wait {seconds} s for another"),
        ),
    )
        .into_response()
}

async fn me(state: &AppState, user: CurrentUser) -> Result<Me, ApiError> {
    let signed_in_with = session::signed_in_with(&state.pool, user).await?;
    super::load_me(state, user.id, signed_in_with).await
}

/// The language of the email: the app's, which it sends as `Accept-Language`.
pub(super) fn language(headers: &HeaderMap) -> Language {
    headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok())
        .map_or(Language::English, Language::from_accept_language)
}

/// The code's hash, with the account's id so equal codes differ.
fn code_hash(user_id: Uuid, code: &str) -> Vec<u8> {
    let mut hash = Sha256::new();
    hash.update(user_id.as_bytes());
    hash.update(code.as_bytes());
    hash.finalize().to_vec()
}

fn nothing_to_confirm() -> ApiError {
    ApiError::conflict(
        "email_confirmed",
        "This account's email needs no confirming",
    )
}

fn mail_unavailable() -> ApiError {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "mail_unavailable",
        "This server sends no email yet: ask whoever runs it",
    )
}

fn code_expired() -> ApiError {
    ApiError::new(
        StatusCode::BAD_REQUEST,
        "code_expired",
        "This code no longer works: ask for a new one",
    )
}
