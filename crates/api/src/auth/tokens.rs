//! Personal access tokens, which only read (issue #124).
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/me/tokens` | the person's tokens, newest first, with their last use |
//! | `POST /api/me/tokens` | a new token ([`NewAccessToken`]); its secret is in this answer only |
//! | `DELETE /api/me/tokens/{id}` | revokes one: it stops working at once |
//! | `GET /api/me/tokens/{id}/uses` | its latest requests ([`USES_SHOWN`]) |
//!
//! A token is `rahvo_pat_` and 32 random bytes; only its SHA-256 is kept, like a
//! session's. Sent as `Authorization: Bearer`, it opens the person's `GET`
//! routes: [`super::session::require_session`] finds it ([`find`]), records the
//! request ([`record_use`]) and answers any other method 403 `read_only_token`
//! ([`read_only`]). Only a session creates or revokes one, so a token never
//! makes another. A token is never logged, and neither is a query string.

use api_types::access_token::{
    AccessToken, AccessTokenCreated, AccessTokenStatus, AccessTokenUse, NewAccessToken,
};
use axum::{
    Json, Router,
    extract::State,
    http::{Method, StatusCode, Uri},
    routing::get,
};
use chrono::{DateTime, Utc};
use rahvo_domain::{
    access_token::{self, PREFIX},
    email::must_confirm,
};
use sqlx::PgPool;
use uuid::Uuid;

use super::session::{Credential, CurrentUser, random_token, token_hash};
use crate::{
    ApiError, AppState,
    json::{JsonBody, PathParam},
};

/// How many of a token's latest requests `GET /api/me/tokens/{id}/uses` shows.
pub const USES_SHOWN: i64 = 100;
/// The most characters of a path kept for a use.
const PATH_MAX_CHARS: usize = 512;

/// The routes, behind a session whose email is confirmed.
pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/me/tokens", get(list).post(create))
        .route("/api/me/tokens/{id}", axum::routing::delete(revoke))
        .route("/api/me/tokens/{id}/uses", get(uses))
}

/// 403 `read_only_token`: a token only reads.
pub(crate) fn read_only() -> ApiError {
    ApiError::new(
        StatusCode::FORBIDDEN,
        "read_only_token",
        "This access token only reads: sign in to change anything",
    )
}

/// The person a live token belongs to: neither revoked nor expired. Never as
/// the admin: a token reads its owner's money, nothing of the server's.
pub(super) async fn find(
    state: &AppState,
    token: &str,
) -> Result<Option<CurrentUser>, sqlx::Error> {
    let row: Option<(Uuid, Uuid, bool, bool, bool)> = sqlx::query_as(
        "SELECT t.id, t.user_id,
                u.email IS NOT NULL, u.email_confirmed_at IS NOT NULL, u.email_trusted
         FROM access_tokens t JOIN users u ON u.id = t.user_id
         WHERE t.token_hash = $1 AND t.revoked_at IS NULL AND t.expires_at > now()",
    )
    .bind(token_hash(token))
    .fetch_optional(&state.pool)
    .await?;
    Ok(
        row.map(|(token_id, id, has_email, confirmed, given)| CurrentUser {
            id,
            is_admin: false,
            credential: Credential::AccessToken(token_id),
            must_confirm_email: must_confirm(has_email, confirmed, given, state.mail.is_some()),
        }),
    )
}

/// Records a request made with a token: when, the method and the path, never
/// the query string. `refused`: a write, answered 403.
pub(super) async fn record_use(
    pool: &PgPool,
    user: CurrentUser,
    method: &Method,
    uri: &Uri,
    refused: bool,
) -> Result<(), sqlx::Error> {
    let Credential::AccessToken(token_id) = user.credential else {
        return Ok(());
    };
    let path: String = uri.path().chars().take(PATH_MAX_CHARS).collect();
    sqlx::query(
        "INSERT INTO access_token_uses (user_id, token_id, method, path, refused)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(user.id)
    .bind(token_id)
    .bind(method.as_str())
    .bind(path)
    .bind(refused)
    .execute(pool)
    .await?;
    Ok(())
}

type Row = (
    Uuid,
    String,
    String,
    DateTime<Utc>,
    DateTime<Utc>,
    Option<DateTime<Utc>>,
    Option<DateTime<Utc>>,
    Option<String>,
    Option<String>,
    Option<bool>,
    i64,
);

/// The tokens of `user_id`, newest first, or only `id`.
async fn load(
    pool: &PgPool,
    user_id: Uuid,
    id: Option<Uuid>,
) -> Result<Vec<AccessToken>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT t.id, t.name,
                CASE WHEN t.revoked_at IS NOT NULL THEN 'revoked'
                     WHEN t.expires_at <= now() THEN 'expired'
                     ELSE 'active' END,
                t.created_at, t.expires_at, t.revoked_at,
                last.used_at, last.method, last.path, last.refused,
                (SELECT count(*) FROM access_token_uses c
                 WHERE c.token_id = t.id AND c.user_id = t.user_id)
         FROM access_tokens t
         LEFT JOIN LATERAL (
             SELECT used_at, method, path, refused FROM access_token_uses u
             WHERE u.token_id = t.id AND u.user_id = t.user_id
             ORDER BY u.used_at DESC, u.id DESC LIMIT 1
         ) last ON true
         WHERE t.user_id = $1 AND ($2::uuid IS NULL OR t.id = $2)
         ORDER BY t.created_at DESC, t.id",
    )
    .bind(user_id)
    .bind(id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(token_from).collect())
}

fn token_from(
    (id, name, status, created_at, expires_at, revoked_at, used_at, method, path, refused, uses): Row,
) -> AccessToken {
    let last_use = match (used_at, method, path, refused) {
        (Some(used_at), Some(method), Some(path), Some(refused)) => Some(AccessTokenUse {
            used_at,
            method,
            path,
            refused,
        }),
        _ => None,
    };
    AccessToken {
        id,
        name,
        status: match status.as_str() {
            "revoked" => AccessTokenStatus::Revoked,
            "expired" => AccessTokenStatus::Expired,
            _ => AccessTokenStatus::Active,
        },
        created_at,
        expires_at,
        revoked_at,
        last_use,
        uses: u32::try_from(uses).unwrap_or(u32::MAX),
    }
}

async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<AccessToken>>, ApiError> {
    Ok(Json(load(&state.pool, user.id, None).await?))
}

/// Only from a session: a token never makes another, whatever its method.
fn session_only(user: CurrentUser) -> Result<(), ApiError> {
    if user.read_only() {
        Err(read_only())
    } else {
        Ok(())
    }
}

async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<NewAccessToken>,
) -> Result<(StatusCode, Json<AccessTokenCreated>), ApiError> {
    session_only(user)?;
    let name = access_token::normalize_name(&body.name)?;
    let days = access_token::days(body.days)?;
    let secret = format!("{PREFIX}{}", random_token());
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO access_tokens (user_id, name, token_hash, expires_at)
         VALUES ($1, $2, $3, now() + make_interval(days => $4))
         RETURNING id",
    )
    .bind(user.id)
    .bind(&name)
    .bind(token_hash(&secret))
    .bind(i32::try_from(days).map_err(|_| ApiError::internal())?)
    .fetch_one(&state.pool)
    .await?;
    tracing::info!(user = %user.id, token = %id, days, "an access token was created");
    let token = load(&state.pool, user.id, Some(id))
        .await?
        .pop()
        .ok_or_else(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        Json(AccessTokenCreated { token, secret }),
    ))
}

async fn revoke(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    session_only(user)?;
    // Revoking one already revoked keeps the first time.
    let found = sqlx::query(
        "UPDATE access_tokens SET revoked_at = coalesce(revoked_at, now())
         WHERE id = $1 AND user_id = $2",
    )
    .bind(id)
    .bind(user.id)
    .execute(&state.pool)
    .await?;
    if found.rows_affected() == 0 {
        return Err(no_token());
    }
    tracing::info!(user = %user.id, token = %id, "an access token was revoked");
    Ok(StatusCode::NO_CONTENT)
}

async fn uses(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<Json<Vec<AccessTokenUse>>, ApiError> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM access_tokens WHERE id = $1 AND user_id = $2)",
    )
    .bind(id)
    .bind(user.id)
    .fetch_one(&state.pool)
    .await?;
    if !exists {
        return Err(no_token());
    }
    let rows: Vec<(DateTime<Utc>, String, String, bool)> = sqlx::query_as(
        "SELECT used_at, method, path, refused FROM access_token_uses
         WHERE token_id = $1 AND user_id = $2
         ORDER BY used_at DESC, id DESC LIMIT $3",
    )
    .bind(id)
    .bind(user.id)
    .bind(USES_SHOWN)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(used_at, method, path, refused)| AccessTokenUse {
                used_at,
                method,
                path,
                refused,
            })
            .collect(),
    ))
}

fn no_token() -> ApiError {
    ApiError::not_found("No such access token")
}
