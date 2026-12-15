use api_types::Health;
use axum::{Json, extract::State};

use crate::{ApiError, AppState};

/// `GET /health`: 200 `{"status":"ok","version":"0.1.0"}` when the API can reach Postgres, else a
/// 503 `unavailable`. Needs no authentication; the container health check and the
/// app use it. The body type comes from `api-types`, shared with the app.
pub(crate) async fn health(State(state): State<AppState>) -> Result<Json<Health>, ApiError> {
    sqlx::query("SELECT 1")
        .execute(&state.pool)
        .await
        .map_err(|error| {
            tracing::warn!(%error, "health check: database unreachable");
            ApiError::unavailable("The database is unreachable")
        })?;
    Ok(Json(Health::ok(env!("CARGO_PKG_VERSION"))))
}
