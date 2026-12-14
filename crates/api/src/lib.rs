//! Rahvo's JSON API.
//!
//! [`app`] builds the router; `main.rs` reads the configuration, connects to
//! Postgres, runs the migrations and serves it, with the compiled app when
//! `RAHVO_WEB_DIR` is set (see [`web`]).

pub mod auth;
pub mod config;
pub mod error;
mod health;
mod json;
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
    /// The code that creates the first account, while there is none.
    pub setup: auth::setup::SetupCode,
    /// Sign-in failures, so repeated ones wait longer.
    pub throttle: auth::throttle::Throttle,
    /// Whether people may create their own account.
    pub sign_up: config::SignUp,
}

impl AppState {
    /// The API alone, without the app.
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            web_dir: None,
            setup: auth::setup::SetupCode::default(),
            throttle: auth::throttle::Throttle::default(),
            sign_up: config::SignUp::Closed,
        }
    }

    /// Lets people create their own account, or not (the default).
    pub fn with_sign_up(mut self, sign_up: config::SignUp) -> Self {
        self.sign_up = sign_up;
        self
    }

    /// Also serves the compiled app in `dir`, if any.
    pub fn with_web_dir(mut self, dir: Option<PathBuf>) -> Self {
        self.web_dir = dir;
        self
    }
}

/// The API's routes, then the app's files when `state.web_dir` is set (see
/// [`web`]). Anything else answers a JSON error (see [`ApiError`]).
///
/// Only `/health`, `/api/setup`, signing in and signing up are public; every other route
/// needs a session (see [`auth`]).
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .merge(auth::public())
        .merge(auth::private(state.clone()))
        .fallback(web::fallback)
        .method_not_allowed_fallback(error::method_not_allowed)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
