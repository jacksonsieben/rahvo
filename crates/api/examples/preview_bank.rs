//! A pretend Enable Banking, so a preview can show connecting a bank without a
//! real application, bank or account. Only the Dockerfile's `preview` target
//! has it; never put it on a real server.
//!
//! It starts by writing what the API needs to talk to it into the folder given
//! as its argument: `key.pem`, a private key it makes now, and `master.key`,
//! the vault's master key. That one is always the same, [`MASTER_KEY`], so the
//! preview's database opens again after a restart; it guards fake data only.
//!
//! The person "signs in at the bank" on `deploy/preview/bank.html`, which the
//! API serves with the app: it allows the accounts, allows none, or cancels.
//! The banks and accounts are invented.
//!
//! Listens on [`LISTEN`], inside the container only.

use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

use aws_lc_rs::{
    encoding::{AsDer, Pkcs8V1Der},
    rsa::{KeyPair, KeySize},
};
use axum::{
    Json, Router,
    extract::{Path, Query},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};

pub const LISTEN: &str = "127.0.0.1:8082";
/// The application's id, as `RAHVO_ENABLEBANKING_APP_ID`.
pub const APP_ID: &str = "00000000-0000-4000-8000-0000000000eb";

/// What `bank.html` sends back as the code.
const ALLOW: &str = "preview-allow";
const ALLOW_NONE: &str = "preview-allow-none";

/// Not a secret: 32 bytes of text, for a preview of fake data.
pub const MASTER_KEY: &[u8; 32] = b"rahvo preview only, not a key!!!";

static SESSIONS: AtomicU64 = AtomicU64::new(0);

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let listener = tokio::net::TcpListener::bind(LISTEN)
        .await
        .expect("the preview bank's port is free");
    // The keys last: the preview waits for them, so the bank already listens.
    let folder = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("usage: preview-bank <folder for key.pem and master.key>"),
    );
    std::fs::create_dir_all(&folder).expect("the folder for the keys can be made");
    std::fs::write(folder.join("key.pem"), private_key()).expect("key.pem is written");
    std::fs::write(folder.join("master.key"), STANDARD.encode(MASTER_KEY))
        .expect("master.key is written");

    axum::serve(listener, router())
        .await
        .expect("the preview bank runs");
}

fn private_key() -> String {
    let key = KeyPair::generate(KeySize::Rsa2048).expect("an RSA key");
    let der: Pkcs8V1Der<'_> = key.as_der().expect("the key in PKCS#8");
    format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(der.as_ref())
    )
}

pub fn router() -> Router {
    Router::new()
        .route(
            "/application",
            get(|| async {
                Json(json!({
                    "name": "Rahvo preview",
                    "environment": "SANDBOX",
                    "active": true,
                    "redirect_urls": [],
                }))
            }),
        )
        .route("/aspsps", get(banks))
        .route("/auth", post(authorize))
        .route("/sessions", post(session))
        .route(
            "/sessions/{id}",
            delete(|| async { Json(json!({ "message": "OK" })) }),
        )
        .route("/accounts/{uid}/balances", get(balances))
}

#[derive(Deserialize)]
struct Country {
    country: Option<String>,
}

/// Two banks in Portugal, one of them in beta; one bank anywhere else.
async fn banks(Query(Country { country }): Query<Country>) -> Json<Value> {
    let country = country.unwrap_or_else(|| "PT".to_owned());
    let bank = |name: &str, days: u64, beta: bool| {
        json!({
            "name": name,
            "country": country,
            "logo": "https://rahvo.app/logo.png",
            "maximum_consent_validity": days * 86_400,
            "beta": beta,
        })
    };
    let banks = if country == "PT" {
        vec![
            bank("Banco Imaginário", 180, false),
            bank("Caixa Inventada", 90, true),
        ]
    } else {
        vec![bank("Example Bank", 180, false)]
    };
    Json(json!({ "aspsps": banks }))
}

/// The bank's page is on Rahvo's own origin: the browser can't reach this server.
async fn authorize(Json(body): Json<Value>) -> Response {
    let redirect = body["redirect_url"].as_str().unwrap_or_default();
    let Some(origin) = redirect
        .find("/api/")
        .map(|end| &redirect[..end])
        .filter(|origin| origin.starts_with("http"))
    else {
        return refuse(StatusCode::BAD_REQUEST, "REDIRECT_URI_NOT_ALLOWED");
    };
    let query = form_urlencoded::Serializer::new(String::new())
        .append_pair("state", body["state"].as_str().unwrap_or_default())
        .append_pair("bank", body["aspsp"]["name"].as_str().unwrap_or_default())
        .finish();
    Json(json!({
        "url": format!("{origin}/preview-bank.html?{query}"),
        "authorization_id": "preview",
    }))
    .into_response()
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

/// The accounts allowed: a current account, a savings account and a wallet in
/// two currencies, the same ones at each connection, as a bank does.
async fn session(Json(Code { code }): Json<Code>) -> Response {
    let accounts = match code.as_str() {
        ALLOW => accounts(),
        ALLOW_NONE => json!([]),
        _ => return refuse(StatusCode::BAD_REQUEST, "WRONG_AUTH_CODE"),
    };
    let n = SESSIONS.fetch_add(1, Ordering::Relaxed);
    let valid_until = chrono::Utc::now() + chrono::Duration::days(90);
    Json(json!({
        "session_id": format!("preview-session-{n}"),
        "accounts": accounts,
        "aspsp": { "name": "Banco Imaginário", "country": "PT" },
        "psu_type": "personal",
        "access": { "valid_until": valid_until.to_rfc3339() },
    }))
    .into_response()
}

fn accounts() -> Value {
    json!([
        {
            "uid": "preview-daily",
            "identification_hash": "cHJldmlldy1kYWlseQ",
            "account_id": { "iban": "PT50000000000000000000154" },
            "name": "Alex Doe",
            "details": "Conta à ordem",
            "currency": "EUR",
            "cash_account_type": "CACC",
        },
        {
            "uid": "preview-savings",
            "identification_hash": "cHJldmlldy1zYXZpbmdz",
            "account_id": { "iban": "PT50000000000000000000262" },
            "product": "Poupança",
            "currency": "EUR",
            "cash_account_type": "SVGS",
        },
        {
            "uid": "preview-wallet",
            "identification_hash": "",
            "account_id": { "other": { "identification": "WALLET-0377", "scheme_name": "BBAN" } },
            "currency": "XXX",
            "cash_account_type": "OTHR",
        },
    ])
}

/// The wallet holds euros and dollars.
async fn balances(Path(_uid): Path<String>) -> Json<Value> {
    Json(json!({ "balances": [
        { "name": "EUR", "balance_amount": { "currency": "EUR", "amount": "120.00" }, "balance_type": "CLBD" },
        { "name": "USD", "balance_amount": { "currency": "USD", "amount": "45.50" }, "balance_type": "CLBD" },
    ] }))
}

fn refuse(status: StatusCode, code: &str) -> Response {
    (status, Json(json!({ "error": code, "message": code }))).into_response()
}
