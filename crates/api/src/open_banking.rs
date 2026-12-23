//! Connecting banks (spec 02): whether this server can, and what it does it with.
//!
//! A server without Enable Banking credentials works, with accounts kept by
//! hand; [`AppState::open_banking`] is `None` then.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use api_types::OpenBankingStatus;
use axum::{Json, Router, extract::State, routing::get};
use tokio::task::JoinSet;

use crate::{
    AppState,
    enable_banking::{self, Bank, EnableBanking, Environment},
    vault::Vault,
};

/// Each country's banks, and when they were asked for.
type BankLists = HashMap<String, (Instant, Arc<Vec<Bank>>)>;

/// How long a country's list of banks is kept (spec 02: a day).
const BANKS_FOR: Duration = Duration::from_secs(24 * 60 * 60);

pub struct OpenBanking {
    pub api: EnableBanking,
    /// Encrypts the session ids and account ids.
    pub vault: Vault,
    /// `RAHVO_PUBLIC_URL`, for the address the banks send people back to.
    pub public_url: Option<String>,
    /// How long a sync waits before it tries a failed call again (spec 02:
    /// 2 s, 10 s, 60 s).
    pub retry_delays: Vec<Duration>,
    banks: Mutex<BankLists>,
    /// What runs in the background, such as the first sync of a connection.
    background: Mutex<JoinSet<()>>,
}

impl OpenBanking {
    pub fn new(api: EnableBanking, vault: Vault) -> Self {
        Self {
            api,
            vault,
            public_url: None,
            retry_delays: rahvo_domain::sync::RETRY_SECONDS
                .iter()
                .map(|&seconds| Duration::from_secs(seconds))
                .collect(),
            banks: Mutex::default(),
            background: Mutex::default(),
        }
    }

    /// Runs `task` in the background, for [`OpenBanking::settled`] to wait for.
    pub(crate) fn spawn(&self, task: impl Future<Output = ()> + Send + 'static) {
        let mut background = self.background.lock().expect("not poisoned");
        while background.try_join_next().is_some() {}
        background.spawn(task);
    }

    /// Waits until nothing runs in the background: for tests, and for a
    /// server that stops.
    pub async fn settled(&self) {
        loop {
            let mut running = std::mem::take(&mut *self.background.lock().expect("not poisoned"));
            if running.is_empty() {
                return;
            }
            while running.join_next().await.is_some() {}
        }
    }

    /// Other waits between tries: none, in tests.
    pub fn with_retry_delays(mut self, delays: Vec<Duration>) -> Self {
        self.retry_delays = delays;
        self
    }

    /// Banks send people back to this address and not to the one each request
    /// came to.
    pub fn with_public_url(mut self, public_url: Option<String>) -> Self {
        self.public_url = public_url;
        self
    }

    /// The banks of `country`, asked for at most once a day.
    pub async fn banks(&self, country: &str) -> Result<Arc<Vec<Bank>>, enable_banking::Error> {
        if let Some((at, banks)) = self.banks.lock().expect("not poisoned").get(country)
            && at.elapsed() < BANKS_FOR
        {
            return Ok(banks.clone());
        }
        let banks = Arc::new(self.api.banks(country).await?);
        self.banks
            .lock()
            .expect("not poisoned")
            .insert(country.to_owned(), (Instant::now(), banks.clone()));
        Ok(banks)
    }
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/open-banking", get(status))
}

async fn status(State(state): State<AppState>) -> Json<OpenBankingStatus> {
    Json(OpenBankingStatus {
        configured: state.open_banking.is_some(),
        country: state.country.clone(),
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
