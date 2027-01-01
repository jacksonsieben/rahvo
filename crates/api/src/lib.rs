//! Rahvo's JSON API.
//!
//! [`app`] builds the router; `main.rs` reads the configuration, connects to
//! Postgres, runs the migrations and serves it, with the compiled app when
//! `RAHVO_WEB_DIR` is set (see [`web`]).

mod analytics;
pub mod auth;
mod background;
pub mod backup;
mod cards;
mod categories;
mod categorise;
mod category_rules;
pub mod cli;
pub mod config;
mod connections;
pub mod edenred;
pub mod enable_banking;
pub mod error;
mod health;
pub mod https;
mod instalments;
mod investments;
mod json;
pub mod mail;
mod month;
pub mod open_banking;
mod plan;
pub mod rates;
mod record;
mod recurring;
mod review;
mod rules;
pub mod sync;
pub mod trading212;
pub mod transfers;
pub mod vault;
pub mod web;

use axum::{
    Router,
    http::{HeaderName, HeaderValue, Method, header},
    middleware,
    routing::get,
};
use std::{path::PathBuf, sync::Arc, time::Duration};

use sqlx::{PgPool, migrate::Migrator};
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    trace::TraceLayer,
};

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
    /// The providers people may sign in with, besides their password.
    pub providers: auth::oauth::Providers,
    /// What connecting banks needs. `None` without credentials: then Rahvo only
    /// has accounts kept by hand.
    pub open_banking: Option<Arc<open_banking::OpenBanking>>,
    /// What reading Trading 212 accounts needs. `None` without a master key.
    pub trading212: Option<Arc<trading212::Trading212>>,
    /// What connecting Edenred cards needs. `None` unless it is turned on and
    /// there is a master key.
    pub edenred: Option<Arc<edenred::Edenred>>,
    /// The country whose banks the app lists first.
    pub country: String,
    /// What sends email. `None` without `RAHVO_SMTP_*`: then sign-up stays
    /// closed and only accounts made by signing up must confirm their email.
    pub mail: Option<mail::Mailer>,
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
            providers: auth::oauth::Providers::default(),
            open_banking: None,
            trading212: None,
            edenred: None,
            country: config::DEFAULT_COUNTRY.to_owned(),
            mail: None,
        }
    }

    /// Sends email through `mail` (none by default).
    pub fn with_mail(mut self, mail: Option<mail::Mailer>) -> Self {
        self.mail = mail;
        self
    }

    /// Whether people may create their own account now: when the server lets
    /// them and can send the code that confirms their email.
    pub fn sign_up_open(&self) -> bool {
        self.sign_up == config::SignUp::Open && self.mail.is_some()
    }

    /// Lists the banks of `country` first (Portugal's by default).
    pub fn with_country(mut self, country: impl Into<String>) -> Self {
        self.country = country.into();
        self
    }

    /// Lets people create their own account, or not (the default).
    pub fn with_sign_up(mut self, sign_up: config::SignUp) -> Self {
        self.sign_up = sign_up;
        self
    }

    /// Lets people sign in with these providers (none by default).
    pub fn with_providers(mut self, providers: auth::oauth::Providers) -> Self {
        self.providers = providers;
        self
    }

    /// Lets people connect banks (off by default).
    pub fn with_open_banking(mut self, open_banking: Option<open_banking::OpenBanking>) -> Self {
        self.open_banking = open_banking.map(Arc::new);
        self
    }

    /// Lets people connect Trading 212 accounts (off by default).
    pub fn with_trading212(mut self, trading212: Option<trading212::Trading212>) -> Self {
        self.trading212 = trading212.map(Arc::new);
        self
    }

    /// Lets people connect Edenred meal cards (off by default).
    pub fn with_edenred(mut self, edenred: Option<edenred::Edenred>) -> Self {
        self.edenred = edenred.map(Arc::new);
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
/// Only `/health`, `/api/setup`, signing in (`/api/session`, `/api/oauth/…`),
/// signing up and the way back from a bank (`/api/connections/callback`) are
/// public; every other route needs a session (see [`auth`]).
/// Rahvo's own apps may call it from their origins (see [`cors`]).
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .merge(auth::public())
        .merge(connections::public())
        .merge(auth::private(state.clone()))
        .merge(money(state.clone()))
        .fallback(web::fallback)
        .method_not_allowed_fallback(error::method_not_allowed)
        .layer(TraceLayer::new_for_http())
        .layer(cors())
        .with_state(state)
}

/// The user's money: the month, the record, the plan and the banks. All of it
/// needs a session, and every query filters on the signed-in user.
fn money(state: AppState) -> Router<AppState> {
    Router::new()
        .merge(month::routes())
        .merge(record::routes())
        .merge(plan::routes())
        .merge(cards::routes())
        .merge(instalments::routes())
        .merge(categories::routes())
        .merge(categorise::routes())
        .merge(category_rules::routes())
        .merge(analytics::routes())
        .merge(open_banking::routes())
        .merge(connections::routes())
        .merge(sync::routes())
        .merge(trading212::routes())
        .merge(edenred::routes())
        .merge(investments::routes())
        .merge(transfers::routes())
        .merge(review::routes())
        .merge(rules::routes())
        .route_layer(middleware::from_fn_with_state(
            state,
            auth::session::require_session,
        ))
}

/// Lets Rahvo's Android and desktop apps ([`auth::session::APP_ORIGINS`]) call
/// the API from their own origin. They ask for their session as a token
/// (`Rahvo-Client: app`) and send it as `Authorization: Bearer`, not as a
/// cookie, so no credentials are allowed. Any other origin
/// gets no CORS headers, and its browser keeps the answers from it.
pub fn cors() -> CorsLayer {
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(
            auth::session::APP_ORIGINS.map(HeaderValue::from_static),
        ))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([
            header::ACCEPT,
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            HeaderName::from_static(auth::session::CLIENT_HEADER),
        ])
        .expose_headers([
            HeaderName::from_static(auth::session::TOKEN_HEADER),
            header::RETRY_AFTER,
        ])
        .max_age(Duration::from_secs(60 * 60))
}
