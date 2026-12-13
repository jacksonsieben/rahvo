//! Rahvo's JSON API.
//!
//! [`app`] builds the router; `main.rs` reads the configuration, connects to
//! Postgres, runs the migrations and serves it.

pub mod config;
pub mod error;
mod health;

use axum::{Router, routing::get};
use sqlx::{PgPool, migrate::Migrator};
use tower_http::trace::TraceLayer;

pub use error::ApiError;

/// The migrations in `migrations/` at the repository root, embedded at build time.
pub static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

/// What every handler can reach.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
}

/// The API's routes. Anything else answers a JSON error (see [`ApiError`]).
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .fallback(error::not_found)
        .method_not_allowed_fallback(error::method_not_allowed)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
