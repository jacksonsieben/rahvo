use std::time::Duration;

use rahvo_api::{
    AppState, MIGRATOR, app,
    auth::{self, oauth::Providers},
    config::{Config, SignUp},
    web,
};
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    if let Err(error) = run().await {
        tracing::error!("{error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let config = Config::from_env()?;
    if let Some(dir) = &config.web_dir {
        if !web::is_app_dir(dir) {
            return Err(format!(
                "RAHVO_WEB_DIR has no index.html: {}",
                dir.display()
            ));
        }
        tracing::info!("serving the app from {}", dir.display());
    }

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
        .map_err(|error| format!("cannot connect to the database: {error}"))?;
    MIGRATOR
        .run(&pool)
        .await
        .map_err(|error| format!("migrations failed: {error}"))?;

    for provider in &config.providers {
        tracing::info!("people can sign in with {}", provider.name);
    }
    let state = AppState::new(pool)
        .with_web_dir(config.web_dir)
        .with_sign_up(config.sign_up)
        .with_providers(Providers::new(config.providers, config.public_url));
    if state.sign_up == SignUp::Open {
        tracing::info!("sign-up is open: anyone who reaches this server can create an account");
    }
    if let Some(code) = auth::setup::prepare(&state.pool, &state.setup)
        .await
        .map_err(|error| format!("cannot read the users: {error}"))?
    {
        tracing::warn!(
            "This server has no account yet. Open Rahvo and create the first one \
             with this setup code: {code}"
        );
    }

    let listener = tokio::net::TcpListener::bind(config.listen)
        .await
        .map_err(|error| format!("cannot listen on {}: {error}", config.listen))?;
    tracing::info!("listening on {}", config.listen);

    axum::serve(listener, app(state))
        .with_graceful_shutdown(shutdown())
        .await
        .map_err(|error| format!("server error: {error}"))
}

/// Ctrl-C, or SIGTERM from `docker compose stop`.
async fn shutdown() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutting down");
}
