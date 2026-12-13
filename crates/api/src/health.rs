use axum::{Json, extract::State};
use serde::Serialize;

use crate::{ApiError, AppState};

#[derive(Serialize)]
pub(crate) struct Health {
    status: &'static str,
    version: &'static str,
}

/// `GET /health`: 200 when the API can reach Postgres, else a 503 `unavailable`.
/// Needs no authentication; the container health check uses it.
pub(crate) async fn health(State(state): State<AppState>) -> Result<Json<Health>, ApiError> {
    sqlx::query("SELECT 1")
        .execute(&state.pool)
        .await
        .map_err(|error| {
            tracing::warn!(%error, "health check: database unreachable");
            ApiError::unavailable("The database is unreachable")
        })?;
    Ok(Json(Health {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
    }))
}
