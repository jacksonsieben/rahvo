use std::{path::PathBuf, time::Duration};

use rahvo_api::{
    AppState, MIGRATOR, app,
    auth::{self, oauth::Providers},
    cli::{self, Command},
    config::{Config, SignUp},
    edenred::{self, Edenred},
    enable_banking::EnableBanking,
    mail::Mailer,
    open_banking::{self, OpenBanking},
    trading212::{self, Trading212},
    vault::{self, SEALED_COLUMNS, Vault},
    web,
};
use sqlx::{PgPool, Postgres, pool::PoolConnection, postgres::PgPoolOptions};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    // Logs go to the terminal, so a command's output can be a file.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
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
    match Command::parse(std::env::args().skip(1))? {
        Command::Serve => serve().await,
        Command::Help => {
            print!("{}", cli::USAGE);
            Ok(())
        }
        Command::BackupKeygen => cli::backup_keygen(),
        Command::BackupEncrypt(public_key) => cli::backup_encrypt(&public_key),
        Command::BackupDecrypt(key_file) => cli::backup_decrypt(&key_file),
        Command::RotateMasterKey(new_key_file) => rotate_master_key(&new_key_file).await,
        Command::RotateDataKey => rotate_data_key().await,
        Command::ForgetDataKey => forget_data_key().await,
    }
}

/// The database with every migration applied.
async fn connect(config: &Config) -> Result<PgPool, String> {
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
    Ok(pool)
}

async fn connection(pool: &PgPool) -> Result<PoolConnection<Postgres>, String> {
    pool.acquire()
        .await
        .map_err(|error| format!("cannot connect to the database: {error}"))
}

/// The vault of a server that has its credentials, and the database.
async fn vault() -> Result<(Vault, PoolConnection<Postgres>), String> {
    let config = Config::from_env()?;
    let pool = connect(&config).await?;
    let master_key = config
        .master_key
        .ok_or("RAHVO_SECRET_KEY_FILE is not set")?;
    let db = connection(&pool).await?;
    Ok((Vault::new(master_key), db))
}

async fn rotate_master_key(new_key_file: &PathBuf) -> Result<(), String> {
    let new = cli::read_master_key(new_key_file)?;
    let (vault, mut db) = vault().await?;
    vault
        .rotate_master_key(&mut db, &new)
        .await
        .map_err(|error| error.to_string())?;
    tracing::info!(
        "done: put the new key in RAHVO_SECRET_KEY_FILE and start Rahvo again; \
         the old key opens nothing now"
    );
    Ok(())
}

async fn rotate_data_key() -> Result<(), String> {
    let (vault, mut db) = vault().await?;
    let count = vault
        .rotate_data_key(&mut db, SEALED_COLUMNS)
        .await
        .map_err(|error| error.to_string())?;
    tracing::info!("done: {count} values encrypted again with a new data key");
    Ok(())
}

async fn forget_data_key() -> Result<(), String> {
    let pool = connect(&Config::from_env()?).await?;
    let forgotten = vault::forget_data_key(&mut *connection(&pool).await?)
        .await
        .map_err(|error| error.to_string())?;
    if forgotten {
        tracing::info!(
            "done: Rahvo makes a new data key when it starts; connect every bank and every Trading 212 account again"
        );
    } else {
        tracing::info!("there was no data key");
    }
    Ok(())
}

async fn serve() -> Result<(), String> {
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

    let pool = connect(&config).await?;
    let vault = config.master_key.map(Vault::new);
    if let Some(vault) = &vault {
        vault
            .prepare(&mut *connection(&pool).await?)
            .await
            .map_err(|error| error.to_string())?;
    }
    let trading212 = vault.clone().map(|vault| {
        if let Some(url) = &config.trading212_url {
            tracing::warn!("Trading 212 stands in at {url}: its accounts are pretend");
        }
        Trading212::new(vault).with_url(config.trading212_url.clone())
    });
    if trading212.is_none() {
        tracing::info!("no master key: Trading 212 accounts can't be connected");
    }
    let edenred = match (config.edenred_enabled, vault.clone()) {
        (false, _) => None,
        (true, None) => {
            tracing::warn!("RAHVO_EDENRED_ENABLED, but no master key: Edenred stays off");
            None
        }
        (true, Some(vault)) => {
            if let Some(url) = &config.edenred_url {
                tracing::warn!("Edenred stands in at {url}: its cards are pretend");
            }
            Some(Edenred::new(vault).with_url(config.edenred_url.clone()))
        }
    };
    let open_banking = match config.open_banking.zip(vault) {
        Some((open_banking, vault)) => {
            let api = match open_banking.url {
                Some(url) => {
                    tracing::warn!("Enable Banking stands in at {url}: banks are pretend");
                    EnableBanking::at(url, open_banking.application)
                }
                None => EnableBanking::new(open_banking.application),
            };
            tokio::spawn(open_banking::check(api.clone()));
            Some(OpenBanking::new(api, vault).with_public_url(config.public_url.clone()))
        }
        None => {
            tracing::info!(
                "no Enable Banking credentials: banks can't be connected, everything else works"
            );
            None
        }
    };

    for provider in &config.providers {
        tracing::info!("people can sign in with {}", provider.name);
    }
    let mail = match &config.smtp {
        Some(smtp) => {
            let mailer = Mailer::smtp(smtp)?;
            tracing::info!(
                "email goes through {}:{} from {}",
                smtp.host,
                smtp.port,
                smtp.from
            );
            // Only said: the server starts all the same, and each send retries.
            let check = mailer.clone();
            tokio::spawn(async move {
                if let Err(error) = check.check().await {
                    tracing::warn!("the SMTP server can't be used yet: {error}");
                }
            });
            Some(mailer)
        }
        None => {
            tracing::warn!(
                "no SMTP server (RAHVO_SMTP_HOST): Rahvo sends no email, so nobody can \
                 confirm theirs and sign-up stays closed"
            );
            None
        }
    };
    let state = AppState::new(pool)
        .with_mail(mail)
        .with_web_dir(config.web_dir)
        .with_sign_up(config.sign_up)
        .with_providers(Providers::new(config.providers, config.public_url))
        .with_open_banking(open_banking)
        .with_trading212(trading212)
        .with_edenred(edenred)
        .with_country(config.country);
    if let Some(open) = state.open_banking.clone() {
        // Four syncs a day of every connection, each at its own minutes.
        rahvo_api::sync::schedule(state.pool.clone(), open);
    }
    if let Some(service) = state.trading212.clone() {
        // The same four, of what each account is worth and what moved in it.
        trading212::sync::schedule(state.pool.clone(), service);
    }
    if let Some(service) = state.edenred.clone() {
        // Four too, none during Edenred's nightly maintenance.
        edenred::sync::schedule(state.pool.clone(), service);
    }
    // Whoever's transfers were never matched, or by an older matcher.
    rahvo_api::transfers::schedule(state.pool.clone());
    rahvo_api::rates::schedule(state.pool.clone());
    if state.sign_up_open() {
        tracing::info!("sign-up is open: anyone who reaches this server can create an account");
    } else if state.sign_up == SignUp::Open {
        tracing::warn!("RAHVO_SIGN_UP=open waits for an SMTP server: sign-up is closed");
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
