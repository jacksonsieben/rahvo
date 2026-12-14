//! Rahvo's JSON API.
//!
//! [`app`] builds the router; `main.rs` reads the configuration, connects to
//! Postgres, runs the migrations and serves it, with the compiled app when
//! `RAHVO_WEB_DIR` is set (see [`web`]).

pub mod config;
pub mod error;
mod health;
pub mod web;

use axum::{Router, routing::get};
use std::path::PathBuf;

use sqlx::{PgPool, migrate::Migrator};
use tower_http::trace::TraceLayer;

pub use error::ApiError;

/// The migrations in `migrations/` at the repository root, embedded at build time.
pub static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

/// What every handler can reach.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    /// The compiled app to serve for paths the API does not route, if any.
    pub web_dir: Option<PathBuf>,
}

impl AppState {
    /// The API alone, without the app.
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            web_dir: None,
        }
    }
}

/// The API's routes, then the app's files when `state.web_dir` is set (see
/// [`web`]). Anything else answers a JSON error (see [`ApiError`]).
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .fallback(web::fallback)
        .method_not_allowed_fallback(error::method_not_allowed)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
