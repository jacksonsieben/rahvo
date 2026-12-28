//! Sessions: a random token in an `HttpOnly` cookie, its SHA-256 in `sessions`.
//!
//! Rahvo's Android and desktop apps (Tauri) are the exception. Their page is not
//! served by the API, so they call it from another origin ([`APP_ORIGINS`]), and
//! their webviews don't keep a cross-site cookie. They sign in with
//! `Rahvo-Client: app` ([`CLIENT_HEADER`]) and get the token in the
//! [`TOKEN_HEADER`] response header instead, which they send back as
//! `Authorization: Bearer`. A page of another site can't send that header: its
//! browser asks first (CORS), and only the apps' origins are let in.
//!
//! Every route behind [`require_session`] needs one; the handler then reads the
//! [`CurrentUser`] and filters every query on its id. It also needs the account's
//! email confirmed, when it must be ([`rahvo_domain::email::must_confirm`]):
//! only signing out, `GET /api/me` and confirming the email do without, behind
//! [`require_any_session`].
//!
//! A personal access token ([`super::tokens`]) opens the same routes, as
//! `Authorization: Bearer rahvo_pat_…`, but only to read: [`with_session`]
//! answers any other method 403 `read_only_token` before the handler runs, and
//! records every request made with it.

use axum::{
    extract::{FromRequestParts, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header, request::Parts},
    middleware::Next,
    response::Response,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rahvo_domain::{
    access_token::{is_access_token, only_reads},
    email::must_confirm,
};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::{ApiError, AppState};

/// The cookie's name.
pub const COOKIE: &str = "rahvo_session";
/// How long a session lasts on a device, from the moment of signing in.
pub const SESSION_DAYS: i32 = 30;
/// The origins of Rahvo's own apps: Tauri on macOS and Linux, then on Windows
/// and Android (plain, or with its HTTPS scheme turned on).
pub const APP_ORIGINS: [&str; 3] = [
    "tauri://localhost",
    "http://tauri.localhost",
    "https://tauri.localhost",
];
/// The response header that hands a new session's token to an app.
pub const TOKEN_HEADER: &str = "rahvo-session";
/// The request header with which an app asks for its session as a token.
pub const CLIENT_HEADER: &str = "rahvo-client";

/// Who is signed in, for a route behind [`require_session`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentUser {
    pub id: Uuid,
    /// Never with an access token: it reads the person's own data only.
    pub is_admin: bool,
    /// What the request came with.
    pub credential: Credential,
    /// The account must confirm its email before anything else.
    pub must_confirm_email: bool,
}

/// What signed a request in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Credential {
    /// A signed-in device, so signing out ends only it.
    Session(Uuid),
    /// A personal access token, which only reads ([`super::tokens`]).
    AccessToken(Uuid),
}

impl CurrentUser {
    /// The session this request came with; `None` for an access token.
    pub fn session_id(&self) -> Option<Uuid> {
        match self.credential {
            Credential::Session(id) => Some(id),
            Credential::AccessToken(_) => None,
        }
    }

    /// Whether the request came with an access token, which only reads.
    pub fn read_only(&self) -> bool {
        matches!(self.credential, Credential::AccessToken(_))
    }
}

/// Reads the user [`require_session`] found. On a route without it, refuses:
/// a handler that asks who is signed in is never public by mistake.
impl<S: Send + Sync> FromRequestParts<S> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, ApiError> {
        parts
            .extensions
            .get::<CurrentUser>()
            .copied()
            .ok_or_else(ApiError::unauthorized)
    }
}

/// The layer on every private route: a request without a live session is
/// answered 401 `unauthorized`, and one whose account must first confirm its
/// email 403 `email_unconfirmed`, before its handler runs.
pub(crate) async fn require_session(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    with_session(&state, request, next, true).await
}

/// [`require_session`] for the few routes an account that must confirm its
/// email may call: signing out, who is signed in, and confirming it.
pub(crate) async fn require_any_session(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    with_session(&state, request, next, false).await
}

async fn with_session(
    state: &AppState,
    mut request: Request,
    next: Next,
    confirmed: bool,
) -> Result<Response, ApiError> {
    let user = match bearer_in(request.headers()) {
        Some(token) if is_access_token(token) => {
            let user = super::tokens::find(state, token)
                .await?
                .ok_or_else(ApiError::unauthorized)?;
            // Recorded before anything else, refused or not.
            let reads = only_reads(request.method().as_str());
            super::tokens::record_use(&state.pool, user, request.method(), request.uri(), !reads)
                .await?;
            if !reads {
                return Err(super::tokens::read_only());
            }
            user
        }
        _ => {
            let token = token_in(request.headers()).ok_or_else(ApiError::unauthorized)?;
            find(state, token)
                .await?
                .ok_or_else(ApiError::unauthorized)?
        }
    };
    if confirmed && user.must_confirm_email {
        return Err(email_unconfirmed());
    }
    request.extensions_mut().insert(user);
    Ok(next.run(request).await)
}

/// 403 `email_unconfirmed`: the account confirms its email first.
pub(crate) fn email_unconfirmed() -> ApiError {
    ApiError::new(
        StatusCode::FORBIDDEN,
        "email_unconfirmed",
        "Confirm your email first: type the code Rahvo sent to it",
    )
}

/// Who is signed in on a public route, if anyone.
pub(crate) async fn signed_in(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<Option<CurrentUser>, sqlx::Error> {
    match token_in(headers) {
        Some(token) => find(state, token).await,
        None => Ok(None),
    }
}

async fn find(state: &AppState, token: &str) -> Result<Option<CurrentUser>, sqlx::Error> {
    let row: Option<(Uuid, Uuid, bool, bool, bool, bool)> = sqlx::query_as(
        "SELECT s.id, s.user_id, u.is_admin,
                u.email IS NOT NULL, u.email_confirmed_at IS NOT NULL, u.email_trusted
         FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = $1 AND s.expires_at > now()",
    )
    .bind(token_hash(token))
    .fetch_optional(&state.pool)
    .await?;
    Ok(row.map(
        |(session_id, id, is_admin, has_email, confirmed, given)| CurrentUser {
            id,
            is_admin,
            credential: Credential::Session(session_id),
            must_confirm_email: must_confirm(has_email, confirmed, given, state.mail.is_some()),
        },
    ))
}

/// Starts a session for `user_id` and returns its token, for the cookie. Drops
/// the user's sessions that have ended on the way. `signed_in_with` is the
/// provider's name, or `None` for a password.
pub(crate) async fn start(
    pool: &PgPool,
    user_id: Uuid,
    signed_in_with: Option<&str>,
) -> Result<String, ApiError> {
    let token = random_token();

    sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND expires_at <= now()")
        .bind(user_id)
        .execute(pool)
        .await?;
    sqlx::query(
        "INSERT INTO sessions (user_id, token_hash, expires_at, signed_in_with)
         VALUES ($1, $2, now() + make_interval(days => $3), $4)",
    )
    .bind(user_id)
    .bind(token_hash(&token))
    .bind(SESSION_DAYS)
    .bind(signed_in_with)
    .execute(pool)
    .await?;
    Ok(token)
}

/// The provider this session was opened with, or `None` for a password and
/// for an access token.
pub(crate) async fn signed_in_with(
    pool: &PgPool,
    user: CurrentUser,
) -> Result<Option<String>, sqlx::Error> {
    let Some(session_id) = user.session_id() else {
        return Ok(None);
    };
    sqlx::query_scalar("SELECT signed_in_with FROM sessions WHERE id = $1 AND user_id = $2")
        .bind(session_id)
        .bind(user.id)
        .fetch_one(pool)
        .await
}

/// Ends one session of the signed-in user. An access token has none: revoking
/// it is how it ends.
pub(crate) async fn end(pool: &PgPool, user: CurrentUser) -> Result<(), sqlx::Error> {
    let Some(session_id) = user.session_id() else {
        return Ok(());
    };
    sqlx::query("DELETE FROM sessions WHERE id = $1 AND user_id = $2")
        .bind(session_id)
        .bind(user.id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Ends every session of the signed-in user but this one (all of them, for
/// an access token), in the caller's transaction.
pub(crate) async fn end_others(
    tx: &mut Transaction<'_, Postgres>,
    user: CurrentUser,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND id IS DISTINCT FROM $2")
        .bind(user.id)
        .bind(user.session_id())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// 32 random bytes, URL-safe: a new session's or access token's secret.
pub(super) fn random_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub(super) fn token_hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// The session token: `Authorization: Bearer` (the apps), else the `Cookie`
/// headers (the web).
pub(crate) fn token_in(headers: &HeaderMap) -> Option<&str> {
    bearer_in(headers).or_else(|| cookie_in(headers, COOKIE))
}

fn bearer_in(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.trim().split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

/// The value of the cookie `cookie`, unless it is empty.
pub(super) fn cookie_in<'a>(headers: &'a HeaderMap, cookie: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, value)| *name == cookie && !value.is_empty())
        .map(|(_, value)| value)
}

/// Whether one of Rahvo's apps asks for the session as a token
/// (`Rahvo-Client: app`), not as a cookie.
pub(crate) fn wants_token(headers: &HeaderMap) -> bool {
    headers
        .get(CLIENT_HEADER)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|client| client.trim().eq_ignore_ascii_case("app"))
}

/// The `Set-Cookie` that holds a new session. `Secure` when the request came
/// over HTTPS (through a proxy that says so), so a plain-HTTP server on a home
/// network still works.
pub(crate) fn set_cookie(token: &str, headers: &HeaderMap) -> HeaderValue {
    let max_age = i64::from(SESSION_DAYS) * 24 * 60 * 60;
    cookie(
        &format!("{COOKIE}={token}; Max-Age={max_age}"),
        "/",
        headers,
    )
}

/// The `Set-Cookie` that removes the session cookie.
pub(crate) fn clear_cookie(headers: &HeaderMap) -> HeaderValue {
    cookie(&format!("{COOKIE}=; Max-Age=0"), "/", headers)
}

/// `start` (the name, value and age) with what every cookie of Rahvo has.
pub(super) fn cookie(start: &str, path: &str, headers: &HeaderMap) -> HeaderValue {
    let secure = if is_https(headers) { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{start}; Path={path}; HttpOnly; SameSite=Lax{secure}"
    ))
    .expect("a cookie of URL-safe characters is a valid header")
}

/// Whether the request reached the proxy in front of Rahvo over HTTPS.
pub(crate) fn is_https(headers: &HeaderMap) -> bool {
    let forwarded_proto = headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .is_some_and(|proto| proto.trim().eq_ignore_ascii_case("https"));
    let forwarded = headers
        .get(header::FORWARDED)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value
                .split([';', ','])
                .any(|part| part.trim().eq_ignore_ascii_case("proto=https"))
        });
    forwarded_proto || forwarded
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.append(*name, HeaderValue::from_static(value));
        }
        map
    }

    #[test]
    fn a_bearer_token_comes_before_the_cookie() {
        let map = headers(&[
            ("authorization", "Bearer abc-123"),
            ("cookie", "rahvo_session=xyz"),
        ]);
        assert_eq!(token_in(&map), Some("abc-123"));
        let map = headers(&[("authorization", "bearer  abc-123 ")]);
        assert_eq!(token_in(&map), Some("abc-123"));
    }

    #[test]
    fn other_authorization_schemes_are_no_token() {
        for value in ["Basic YWxleDpwdw==", "Bearer ", "Bearer", "abc-123"] {
            let map = headers(&[("authorization", value), ("cookie", "rahvo_session=xyz")]);
            assert_eq!(token_in(&map), Some("xyz"), "{value}");
        }
    }

    #[test]
    fn only_an_app_asking_for_it_gets_a_token() {
        for client in ["app", "App", " app "] {
            assert!(
                wants_token(&headers(&[("rahvo-client", client)])),
                "{client}"
            );
        }
        for client in ["", "web", "apps"] {
            assert!(
                !wants_token(&headers(&[("rahvo-client", client)])),
                "{client}"
            );
        }
        assert!(!wants_token(&headers(&[("origin", APP_ORIGINS[0])])));
        assert!(!wants_token(&HeaderMap::new()));
    }

    #[test]
    fn the_token_is_found_among_other_cookies() {
        let map = headers(&[("cookie", "theme=dark; rahvo_session=abc-123; lang=pt")]);
        assert_eq!(token_in(&map), Some("abc-123"));
        let map = headers(&[("cookie", "theme=dark"), ("cookie", "rahvo_session=xyz")]);
        assert_eq!(token_in(&map), Some("xyz"));
    }

    #[test]
    fn no_or_an_empty_cookie_is_no_token() {
        assert_eq!(token_in(&headers(&[])), None);
        assert_eq!(token_in(&headers(&[("cookie", "rahvo_session=")])), None);
        assert_eq!(token_in(&headers(&[("cookie", "xrahvo_session=1")])), None);
    }

    #[test]
    fn the_cookie_is_http_only_and_secure_behind_https() {
        let plain = set_cookie("t0k", &headers(&[]));
        assert_eq!(
            plain,
            "rahvo_session=t0k; Max-Age=2592000; Path=/; HttpOnly; SameSite=Lax"
        );
        let secure = set_cookie("t0k", &headers(&[("x-forwarded-proto", "https")]));
        assert!(secure.to_str().unwrap().ends_with("; Secure"));
        let secure = clear_cookie(&headers(&[("forwarded", "for=x;proto=https")]));
        assert!(secure.to_str().unwrap().contains("Max-Age=0"));
        assert!(secure.to_str().unwrap().ends_with("; Secure"));
    }

    #[test]
    fn tokens_hash_to_32_bytes() {
        assert_eq!(token_hash("abc").len(), 32);
        assert_ne!(token_hash("abc"), token_hash("abd"));
    }
}
