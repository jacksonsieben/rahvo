//! Connecting banks (spec 02): whether this server can, and what it does it with.
//!
//! A server without Enable Banking credentials works, with accounts kept by
//! hand; [`AppState::open_banking`] is `None` then.

use api_types::OpenBankingStatus;
use axum::{Json, Router, extract::State, routing::get};

use crate::{
    AppState,
    enable_banking::{EnableBanking, Environment},
    vault::Vault,
};

pub struct OpenBanking {
    pub api: EnableBanking,
    /// Encrypts the session ids and account ids.
    pub vault: Vault,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/open-banking", get(status))
}

async fn status(State(state): State<AppState>) -> Json<OpenBankingStatus> {
    Json(OpenBankingStatus {
        configured: state.open_banking.is_some(),
    })
}

/// Asks Enable Banking about the application and logs the answer, so wrong
/// credentials show when the server starts and not at the first bank. Rahvo
/// starts either way.
pub async fn check(api: EnableBanking) {
    match api.application().await {
        Ok(found) if !found.active => tracing::warn!(
            "Enable Banking has not activated the application \"{}\": no bank can be connected yet",
            found.name
        ),
        Ok(found) => {
            let pretend = match found.environment {
                Environment::Sandbox => ", a sandbox with pretend banks",
                Environment::Production => "",
            };
            tracing::info!(
                "people can connect banks: Enable Banking knows the application \"{}\"{pretend}",
                found.name
            );
        }
        Err(error) => tracing::warn!("cannot check the Enable Banking credentials: {error}"),
    }
}
