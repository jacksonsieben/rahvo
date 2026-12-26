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
//! The banks, accounts and transactions are invented; the transactions' days
//! are counted back from today, so a preview always has a recent month.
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
    http::{HeaderMap, StatusCode},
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
/// The one account of the seeded users' bank (`deploy/preview/seed.sql`).
const ALLOW_MAIN: &str = "preview-allow-main";
/// At a renewal: only the current account of before, and a new one.
const ALLOW_OTHERS: &str = "preview-allow-others";

/// Not a secret: 32 bytes of text, for a preview of fake data.
pub const MASTER_KEY: &[u8; 32] = b"rahvo preview only, not a key!!!";

const DAILY_IBAN: &str = "PT50000000000000000000154";
const SAVINGS_IBAN: &str = "PT50000000000000000000262";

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
        .route("/accounts/{uid}/transactions", get(transactions))
}

#[derive(Deserialize)]
struct Country {
    country: Option<String>,
}

/// Three banks in Portugal, one of them in beta; one bank anywhere else. Banco
/// Exemplo is where the seeded users are connected.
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
            bank("Banco Exemplo", 180, false),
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

/// The accounts allowed: a current account, a savings account, a wallet in two
/// currencies and a credit card, the same ones at each connection, as a bank does.
async fn session(Json(Code { code }): Json<Code>) -> Response {
    let accounts = match code.as_str() {
        ALLOW => accounts(),
        ALLOW_NONE => json!([]),
        ALLOW_MAIN => json!([main_account()]),
        ALLOW_OTHERS => json!([accounts()[0], joint_account()]),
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
            "account_id": { "iban": DAILY_IBAN },
            "name": "Alex Doe",
            "details": "Conta à ordem",
            "currency": "EUR",
            "cash_account_type": "CACC",
        },
        {
            "uid": "preview-savings",
            "identification_hash": "cHJldmlldy1zYXZpbmdz",
            "account_id": { "iban": SAVINGS_IBAN },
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
        {
            "uid": "preview-card",
            "identification_hash": "cHJldmlldy1jYXJk",
            "account_id": {
                "other": { "identification": "400000******0777", "scheme_name": "CPAN" },
            },
            "product": "Cartão Azul",
            "currency": "EUR",
            "cash_account_type": "CARD",
            "credit_limit": { "currency": "EUR", "amount": "1500.00" },
        },
    ])
}

fn main_account() -> Value {
    json!({
        "uid": "preview-main",
        "identification_hash": "preview-main",
        "account_id": { "iban": "PT50000000000000000000099" },
        "details": "Main account",
        "currency": "EUR",
        "cash_account_type": "CACC",
    })
}

fn joint_account() -> Value {
    json!({
        "uid": "preview-joint",
        "identification_hash": "cHJldmlldy1qb2ludA",
        "account_id": { "iban": "PT50000000000000000000370" },
        "details": "Conta conjunta",
        "currency": "EUR",
        "cash_account_type": "CACC",
    })
}

fn day(days_ago: i64) -> String {
    (chrono::Utc::now().date_naive() - chrono::Duration::days(days_ago)).to_string()
}

/// Each account's balances; the wallet holds euros and dollars.
async fn balances(Path(uid): Path<String>) -> Json<Value> {
    let balance = |currency: &str, amount: &str, kind: &str| {
        json!({
            "name": kind,
            "balance_amount": { "currency": currency, "amount": amount },
            "balance_type": kind,
            "reference_date": day(0),
        })
    };
    let balances = match uid.as_str() {
        "preview-daily" => vec![
            balance("EUR", "1284.37", "CLBD"),
            balance("EUR", "1242.27", "ITAV"),
        ],
        "preview-savings" => vec![balance("EUR", "5300.00", "CLBD")],
        "preview-card" => vec![
            balance("EUR", "-131.30", "CLBD"),
            balance("EUR", "1368.70", "ITAV"),
        ],
        "preview-main" => vec![balance("EUR", "1130.00", "CLBD")],
        "preview-joint" => vec![balance("EUR", "640.00", "CLBD")],
        _ => vec![
            balance("EUR", "120.00", "CLBD"),
            balance("USD", "45.50", "CLBD"),
        ],
    };
    Json(json!({ "balances": balances }))
}

#[derive(Deserialize)]
struct Window {
    date_from: Option<chrono::NaiveDate>,
    date_to: Option<chrono::NaiveDate>,
    continuation_key: Option<String>,
    strategy: Option<String>,
}

/// One transaction as a bank sends it.
struct Tx {
    days_ago: i64,
    /// Negative is money out.
    amount: &'static str,
    currency: &'static str,
    party: &'static str,
    text: &'static str,
    status: &'static str,
    id: Option<&'static str>,
    /// The other side's account, when the bank says it.
    iban: Option<&'static str>,
}

const fn tx(days_ago: i64, amount: &'static str, party: &'static str, text: &'static str) -> Tx {
    Tx {
        days_ago,
        amount,
        currency: "EUR",
        party,
        text,
        status: "BOOK",
        id: None,
        iban: None,
    }
}

const fn with_id(mut tx: Tx, id: &'static str) -> Tx {
    tx.id = Some(id);
    tx
}

const fn to_or_from(mut tx: Tx, iban: &'static str) -> Tx {
    tx.iban = Some(iban);
    tx
}

const fn pending(mut tx: Tx) -> Tx {
    tx.status = "PDNG";
    tx
}

const fn usd(mut tx: Tx) -> Tx {
    tx.currency = "USD";
    tx
}

/// What each account moved, over two months. Some have the bank's id and some
/// none (Rahvo hashes those), two coffees are the same, a card payment was in
/// dollars, and two are still pending. What goes to the savings account names
/// it, and arrives there the same day.
fn movements(uid: &str) -> Vec<Tx> {
    match uid {
        "preview-daily" => vec![
            with_id(tx(52, "2450.00", "Northwind Ltd", "Salary"), "pv-d-001"),
            with_id(tx(50, "-850.00", "Senhorio Lda", "Rent"), "pv-d-002"),
            tx(47, "-62.40", "Mercado Central", "Groceries"),
            tx(45, "-140.00", "Águas e Luz", "Electricity and water"),
            tx(40, "-3.20", "Café Avenida", "Coffee"),
            tx(40, "-3.20", "Café Avenida", "Coffee"),
            to_or_from(
                with_id(tx(36, "-300.00", "Alex Doe", "To savings"), "pv-d-003"),
                SAVINGS_IBAN,
            ),
            tx(30, "-18.90", "Cloud Music", "Card payment USD 20.00"),
            with_id(tx(22, "2450.00", "Northwind Ltd", "Salary"), "pv-d-004"),
            with_id(tx(20, "-850.00", "Senhorio Lda", "Rent"), "pv-d-005"),
            tx(17, "-54.75", "Mercado Central", "Groceries"),
            tx(14, "-25.00", "Telefonia Norte", "Phone"),
            tx(9, "-3.20", "Café Avenida", "Coffee"),
            tx(6, "-41.30", "Mercado Central", "Groceries"),
            to_or_from(
                with_id(tx(5, "-300.00", "Alex Doe", "To savings"), "pv-d-006"),
                SAVINGS_IBAN,
            ),
            tx(2, "-12.00", "Livraria do Porto", "Books"),
            pending(tx(1, "-35.10", "Restaurante Mar", "Dinner")),
            pending(tx(0, "-7.00", "Metro", "Transport")),
        ],
        "preview-savings" => vec![
            to_or_from(
                with_id(
                    tx(36, "300.00", "Alex Doe", "From current account"),
                    "pv-s-001",
                ),
                DAILY_IBAN,
            ),
            to_or_from(
                with_id(
                    tx(5, "300.00", "Alex Doe", "From current account"),
                    "pv-s-002",
                ),
                DAILY_IBAN,
            ),
        ],
        // Each is booked two days after the purchase.
        "preview-card" => vec![
            with_id(tx(24, "-64.90", "Sapataria Lima", "Shoes"), "pv-c-001"),
            with_id(tx(11, "-52.40", "Restaurante Mar", "Dinner"), "pv-c-002"),
            with_id(tx(1, "-14.00", "Cinema Central", "Cinema"), "pv-c-003"),
        ],
        // What came while the access was over.
        "preview-main" => vec![
            with_id(tx(1, "-23.40", "Corner Market", "Groceries"), "pv-m-001"),
            with_id(tx(0, "-3.20", "Blue Cafe", "Coffee"), "pv-m-002"),
        ],
        "preview-joint" => vec![
            with_id(
                tx(11, "700.00", "Alex Doe", "To the joint account"),
                "pv-j-001",
            ),
            with_id(tx(4, "-60.00", "Jardim Verde", "Plants"), "pv-j-002"),
        ],
        _ => vec![
            tx(25, "-15.00", "Feira da Ladra", "Market"),
            usd(tx(12, "-9.50", "Corner Store", "Snacks")),
            tx(3, "-8.00", "Pastelaria", "Pastries"),
        ],
    }
}

fn as_sent(uid: &str, tx: &Tx) -> Value {
    let bought = tx.days_ago + if uid == "preview-card" { 2 } else { 0 };
    let (sign, amount) = match tx.amount.strip_prefix('-') {
        Some(amount) => ("DBIT", amount),
        None => ("CRDT", tx.amount),
    };
    let party = json!({ "name": tx.party });
    let mut sent = json!({
        "entry_reference": tx.id,
        "transaction_amount": { "currency": tx.currency, "amount": amount },
        "credit_debit_indicator": sign,
        "status": tx.status,
        "booking_date": (tx.status == "BOOK").then(|| day(tx.days_ago)),
        "value_date": day(tx.days_ago),
        "transaction_date": day(bought),
        "remittance_information": [tx.text],
    });
    sent[if sign == "DBIT" { "creditor" } else { "debtor" }] = party;
    if let Some(iban) = tx.iban {
        let account = if sign == "DBIT" {
            "creditor_account"
        } else {
            "debtor_account"
        };
        sent[account] = json!({ "iban": iban });
    }
    if tx.text.starts_with("Card payment USD") {
        sent["exchange_rate"] = json!({
            "unit_currency": "USD",
            "exchange_rate": "0.945",
            "source_currency": "USD",
            "target_currency": "EUR",
            "instructed_amount": { "currency": "USD", "amount": "20.00" },
        });
    }
    sent
}

/// The account's transactions in the days asked for, newest first, in pages of
/// ten: the second page needs the first one's `continuation_key`. Like many
/// banks, more than 90 days only while the person is there, unless the longest
/// period is asked for.
async fn transactions(
    Path(uid): Path<String>,
    Query(window): Query<Window>,
    headers: HeaderMap,
) -> Response {
    let today = chrono::Utc::now().date_naive();
    let from = window
        .date_from
        .unwrap_or(today - chrono::Duration::days(90));
    let to = window.date_to.unwrap_or(today);
    if from < today - chrono::Duration::days(90)
        && window.strategy.as_deref() != Some("longest")
        && !headers.contains_key("psu-ip-address")
    {
        return refuse(
            StatusCode::UNPROCESSABLE_ENTITY,
            "WRONG_TRANSACTIONS_PERIOD",
        );
    }
    let mut all: Vec<Value> = movements(&uid)
        .iter()
        .rev()
        .filter(|tx| {
            let on = today - chrono::Duration::days(tx.days_ago);
            from <= on && on <= to
        })
        .map(|tx| as_sent(&uid, tx))
        .collect();
    let page = match window.continuation_key.as_deref() {
        Some("page-2") => all.split_off(all.len().min(10)),
        _ => {
            all.truncate(10);
            all
        }
    };
    let more = window.continuation_key.is_none() && page.len() == 10;
    Json(json!({
        "transactions": page,
        "continuation_key": more.then_some("page-2"),
    }))
    .into_response()
}

fn refuse(status: StatusCode, code: &str) -> Response {
    (status, Json(json!({ "error": code, "message": code }))).into_response()
}
