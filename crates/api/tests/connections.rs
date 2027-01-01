//! Connecting a bank and syncing it (spec 02), against Postgres (see `db.rs`
//! for `DATABASE_URL`) and a pretend Enable Banking. The banks, people,
//! accounts and transactions are invented.

mod common;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use aws_lc_rs::{
    encoding::{AsDer, Pkcs8V1Der},
    rsa::{KeyPair, KeySize},
};
use axum::{
    Json, Router,
    extract::{Path, Query},
    http::{HeaderMap, Method, StatusCode},
    routing::{delete, get, post},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{Datelike, Days, NaiveDate, Utc};
use common::{assert_error, call, call_with};
use rahvo_api::{
    AppState, app,
    enable_banking::{Application, EnableBanking},
    open_banking::OpenBanking,
    vault::{MasterKey, Vault},
};
use serde_json::{Value, json};
use sqlx::PgPool;

const UID_DAILY: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const UID_SAVINGS: &str = "aaaaaaaa-0000-4000-8000-000000000002";
const UID_WALLET: &str = "aaaaaaaa-0000-4000-8000-000000000003";
const SESSION: &str = "bbbbbbbb-0000-4000-8000-000000000001";
/// Another session has other ids for the same accounts.
const NEXT_SESSION: &str = "bbbbbbbb-0000-4000-8000-000000000002";
const NEXT_UID_DAILY: &str = "aaaaaaaa-0000-4000-8000-000000000011";
const NEXT_UID_JOINT: &str = "aaaaaaaa-0000-4000-8000-000000000014";

/// What the pretend Enable Banking was asked, and what it answers.
#[derive(Default)]
struct Bank {
    calls: Vec<String>,
    /// The last `POST /auth` body.
    auth: Value,
    /// What `POST /sessions` answers: `None` for an error.
    session: Option<Value>,
    /// What `GET /accounts/{uid}/transactions` answers, by uid; nothing for
    /// the others.
    transactions: HashMap<String, Vec<Value>>,
    /// What `GET /accounts/{uid}/balances` answers, by uid; the same ones for
    /// the others.
    balances: HashMap<String, Value>,
    /// One more bank that `GET /aspsps` lists.
    also: Option<&'static str>,
    /// An error that route answers instead: its status and Enable Banking's code.
    refuse: Option<(StatusCode, &'static str)>,
    /// Whether the bank gives the days a call for transactions asks for;
    /// `None` when it gives any. If not, `WRONG_TRANSACTIONS_PERIOD`.
    gives: Option<fn(&Asked) -> bool>,
    /// `DELETE /sessions/{id}` fails.
    keeps_sessions: bool,
    /// The server's, to wait for the syncs it starts in the background.
    open: Option<Arc<OpenBanking>>,
}

/// What a call for transactions says of its period.
struct Asked {
    from: String,
    /// `strategy=longest`.
    longest: bool,
    /// The address of the person at the screen, if one is.
    person: Option<String>,
}

type Shared = Arc<Mutex<Bank>>;

fn session(accounts: Value) -> Value {
    json!({
        "session_id": SESSION,
        "accounts": accounts,
        "aspsp": { "name": "Example Bank", "country": "PT" },
        "psu_type": "personal",
        "access": { "valid_until": "2027-06-16T10:00:00+00:00" },
    })
}

/// A current account with an IBAN, a savings account, a wallet in two
/// currencies without an id of the bank, and one the consent doesn't cover.
fn accounts() -> Value {
    json!([
        {
            "uid": UID_DAILY,
            "identification_hash": "aW52ZW50ZWQtZGFpbHk",
            "account_id": { "iban": "PT50000000000000000000001" },
            "name": "Alex Doe",
            "details": "Daily",
            "product": "Current account",
            "currency": "EUR",
            "cash_account_type": "CACC",
        },
        {
            "uid": UID_SAVINGS,
            "identification_hash": "aW52ZW50ZWQtc2F2aW5ncw",
            "account_id": { "iban": "PT50000000000000000000002" },
            "product": "Savings account",
            "currency": "EUR",
            "cash_account_type": "SVGS",
        },
        {
            "uid": UID_WALLET,
            "identification_hash": "",
            "account_id": { "other": { "identification": "WALLET-0154", "scheme_name": "BBAN" } },
            "currency": "XXX",
            "cash_account_type": "OTHR",
        },
        {
            "uid": null,
            "identification_hash": "aW52ZW50ZWQtbG9hbg",
            "currency": "EUR",
            "cash_account_type": "LOAN",
        },
    ])
}

fn today() -> NaiveDate {
    Utc::now().date_naive()
}

fn days_ago(days: u64) -> String {
    (today() - Days::new(days)).to_string()
}

/// A transaction as Enable Banking sends it; `amount` with a sign.
fn sent(id: Option<&str>, status: &str, days: u64, amount: &str, text: &str) -> Value {
    let (sign, amount) = match amount.strip_prefix('-') {
        Some(amount) => ("DBIT", amount),
        None => ("CRDT", amount),
    };
    json!({
        "entry_reference": id,
        "transaction_amount": { "currency": "EUR", "amount": amount },
        "credit_debit_indicator": sign,
        "status": status,
        "booking_date": (status == "BOOK").then(|| days_ago(days)),
        "value_date": days_ago(days),
        "remittance_information": [text],
    })
}

/// Daily's last days: four booked (two identical coffees, without an id of
/// the bank), one pending, one cancelled, one in dollars and one that can't be
/// read.
fn daily_movements() -> Vec<Value> {
    let mut dollars = sent(Some("E-9"), "BOOK", 2, "-5.00", "Card payment");
    dollars["transaction_amount"]["currency"] = json!("USD");
    let mut broken = sent(Some("E-8"), "BOOK", 2, "-1.00", "Broken");
    broken["transaction_amount"]["amount"] = json!("one euro");
    vec![
        sent(Some("E-1"), "BOOK", 3, "-12.30", "Groceries"),
        sent(None, "BOOK", 2, "-1.80", "Coffee"),
        sent(None, "BOOK", 2, "-1.80", "Coffee"),
        sent(Some("E-2"), "BOOK", 1, "100.00", "Refund"),
        sent(None, "PDNG", 0, "-42.10", "Hotel"),
        sent(Some("E-3"), "CNCL", 1, "-5.00", "Cancelled"),
        dollars,
        broken,
    ]
}

/// Enable Banking, pretend, on a port of its own.
async fn pretend_bank() -> (String, Shared) {
    let shared: Shared = Arc::new(Mutex::new(Bank {
        session: Some(session(accounts())),
        transactions: HashMap::from([(UID_DAILY.to_owned(), daily_movements())]),
        ..Bank::default()
    }));
    let seen = |shared: &Shared, line: String| shared.lock().unwrap().calls.push(line);
    let router = Router::new()
        .route(
            "/aspsps",
            get({
                let shared = shared.clone();
                move |Query(query): Query<Vec<(String, String)>>| async move {
                    seen(&shared, format!("GET /aspsps {query:?}"));
                    let mut banks = json!([
                        { "name": "Example Bank", "country": "PT", "logo": "https://bank.example.com/logo.png", "maximum_consent_validity": 15_552_000, "beta": false },
                        { "name": "another bank", "country": "PT", "logo": "https://bank.example.com/logo.png", "maximum_consent_validity": 7_776_000, "beta": true },
                    ]);
                    if let Some(name) = shared.lock().unwrap().also {
                        let mut bank = banks[0].clone();
                        bank["name"] = json!(name);
                        banks.as_array_mut().unwrap().push(bank);
                    }
                    Json(json!({ "aspsps": banks }))
                }
            }),
        )
        .route(
            "/auth",
            post({
                let shared = shared.clone();
                move |Json(body): Json<Value>| async move {
                    seen(&shared, "POST /auth".to_owned());
                    shared.lock().unwrap().auth = body;
                    Json(json!({ "url": "https://bank.example.com/sign-in?invented=1", "authorization_id": "x" }))
                }
            }),
        )
        .route(
            "/sessions",
            post({
                let shared = shared.clone();
                move |Json(body): Json<Value>| async move {
                    seen(&shared, format!("POST /sessions {}", body["code"]));
                    match shared.lock().unwrap().session.clone() {
                        Some(session) => (StatusCode::OK, Json(session)),
                        None => (
                            StatusCode::BAD_REQUEST,
                            Json(json!({ "code": 400, "message": "Wrong code", "error": "WRONG_AUTH_CODE" })),
                        ),
                    }
                }
            }),
        )
        .route(
            "/sessions/{id}",
            delete({
                let shared = shared.clone();
                move |Path(id): Path<String>| async move {
                    seen(&shared, format!("DELETE /sessions/{id}"));
                    if shared.lock().unwrap().keeps_sessions {
                        return (StatusCode::BAD_GATEWAY, Json(json!({ "error": "ASPSP_ERROR" })));
                    }
                    (StatusCode::OK, Json(json!({ "message": "OK" })))
                }
            }),
        )
        .route(
            "/accounts/{uid}/balances",
            get({
                let shared = shared.clone();
                move |Path(uid): Path<String>| async move {
                    seen(&shared, format!("GET balances {uid}"));
                    if let Some(balances) = shared.lock().unwrap().balances.get(&uid) {
                        return Json(json!({ "balances": balances }));
                    }
                    Json(json!({ "balances": [
                        { "name": "EUR", "balance_amount": { "currency": "EUR", "amount": "10.00" }, "balance_type": "CLBD" },
                        { "name": "USD", "balance_amount": { "currency": "USD", "amount": "20.00" }, "balance_type": "CLBD" },
                        { "name": "EUR", "balance_amount": { "currency": "EUR", "amount": "10.00" }, "balance_type": "ITAV" },
                    ] }))
                }
            }),
        )
        .route(
            "/accounts/{uid}/transactions",
            get({
                let shared = shared.clone();
                // Three a page.
                move |Path(uid): Path<String>, Query(query): Query<HashMap<String, String>>, headers: HeaderMap| async move {
                    let page = query.get("continuation_key").map_or(0, |key| key.parse().unwrap());
                    let from = query.get("date_from").cloned().unwrap_or_default();
                    seen(&shared, format!("GET transactions {uid} from {from} page {page}"));
                    let bank = shared.lock().unwrap();
                    if let Some((status, code)) = bank.refuse {
                        return (status, Json(json!({ "code": status.as_u16(), "message": "No", "error": code })));
                    }
                    let asked = Asked {
                        from,
                        longest: query.get("strategy").is_some_and(|s| s == "longest"),
                        person: headers.get("psu-ip-address").map(|ip| ip.to_str().unwrap().to_owned()),
                    };
                    if bank.gives.is_some_and(|gives| !gives(&asked)) {
                        return (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({
                            "code": 422,
                            "message": "Wrong transactions period requested",
                            "error": "WRONG_TRANSACTIONS_PERIOD",
                        })));
                    }
                    let all = bank.transactions.get(&uid).cloned().unwrap_or_default();
                    let rest: Vec<Value> = all.into_iter().skip(page * 3).collect();
                    let more = rest.len() > 3;
                    let this: Vec<Value> = rest.into_iter().take(3).collect();
                    (StatusCode::OK, Json(json!({
                        "transactions": this,
                        "continuation_key": more.then(|| (page + 1).to_string()),
                    })))
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (address, shared)
}

fn pem(key: &KeyPair) -> String {
    let der: Pkcs8V1Der<'_> = key.as_der().unwrap();
    format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(der.as_ref())
    )
}

/// A server that can connect banks, and what its pretend bank saw.
async fn server(pool: PgPool) -> (Router, Shared) {
    let (address, shared) = pretend_bank().await;
    let key = KeyPair::generate(KeySize::Rsa2048).unwrap();
    let application = Application::new("11111111-2222-4333-8444-555555555555", &pem(&key)).unwrap();
    let master = MasterKey::parse(&STANDARD.encode([7u8; 32])).unwrap();
    // As the server does when it starts: the data key the values are sealed with.
    let vault = Vault::new(master);
    vault
        .prepare(&mut pool.acquire().await.unwrap())
        .await
        .unwrap();
    let open_banking = OpenBanking::new(EnableBanking::at(address, application), vault)
        .with_public_url(Some("https://rahvo.example.com".to_owned()))
        .with_retry_delays(Vec::new());
    let state = AppState::new(pool).with_open_banking(Some(open_banking));
    state.setup.set("K7QM-4TPA");
    shared.lock().unwrap().open = state.open_banking.clone();
    (app(state), shared)
}

/// Waits for the syncs the server started on its own, such as the first one
/// of a new connection.
async fn settle(shared: &Shared) {
    let open = shared.lock().unwrap().open.clone().unwrap();
    open.settled().await;
}

struct User<'a> {
    app: &'a Router,
    cookie: String,
}

impl User<'_> {
    async fn try_to(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let answer = call(self.app, method, path, Some(&self.cookie), body).await;
        (answer.status, answer.body)
    }

    async fn get(&self, path: &str) -> Value {
        let (status, body) = self.try_to(Method::GET, path, None).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        body
    }

    async fn refused(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        code: &str,
    ) -> StatusCode {
        let (status, answer) = self.try_to(method, path, body).await;
        assert_error(&answer, code);
        status
    }

    /// Starts connecting Example Bank and returns the `state` it was given.
    async fn start(&self, shared: &Shared) -> String {
        self.start_at("Example Bank", shared).await
    }

    async fn start_at(&self, bank: &str, shared: &Shared) -> String {
        let body = json!({ "bank": bank, "country": "pt" });
        let (status, answer) = self
            .try_to(Method::POST, "/api/connections", Some(body))
            .await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        assert_eq!(
            answer,
            json!({ "url": "https://bank.example.com/sign-in?invented=1" })
        );
        shared.lock().unwrap().auth["state"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// Comes back from the bank in this user's browser; returns where to.
    async fn back(&self, query: &str) -> String {
        back(self.app, Some(&self.cookie), query).await
    }

    async fn accounts(&self) -> Vec<Value> {
        self.get("/api/accounts").await.as_array().unwrap().clone()
    }
}

async fn back(app: &Router, cookie: Option<&str>, query: &str) -> String {
    let path = format!("/api/connections/callback?{query}");
    let answer = call(app, Method::GET, &path, cookie, None).await;
    assert_eq!(answer.status, StatusCode::SEE_OTHER, "{}", answer.body);
    assert_eq!(answer.headers["cache-control"], "no-store");
    answer.headers["location"].to_str().unwrap().to_owned()
}

fn connected(location: &str) -> String {
    location
        .strip_prefix("/accounts?connected=")
        .unwrap_or_else(|| panic!("{location}"))
        .to_owned()
}

async fn two_users(app: &Router) -> (User<'_>, User<'_>) {
    let setup = json!({
        "code": "k7qm 4tpa",
        "name": "Alex Doe",
        "email": "alex@example.com",
        "password": "a long admin passphrase",
    });
    let answer = call(app, Method::POST, "/api/setup", None, Some(setup)).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    let alex = User {
        app,
        cookie: answer.session_cookie(),
    };
    let rui =
        json!({ "name": "Rui", "email": "rui@example.com", "password": "another long passphrase" });
    let (status, body) = alex.try_to(Method::POST, "/api/users", Some(rui)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let body = json!({ "email": "rui@example.com", "password": "another long passphrase" });
    let answer = call(app, Method::POST, "/api/session", None, Some(body)).await;
    let rui = User {
        app,
        cookie: answer.session_cookie(),
    };
    (alex, rui)
}

fn names(accounts: &[Value]) -> Vec<(String, String, String)> {
    let mut found: Vec<_> = accounts
        .iter()
        .map(|a| {
            (
                a["name"].as_str().unwrap().to_owned(),
                a["kind"].as_str().unwrap().to_owned(),
                a["currency"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    found.sort();
    found
}

#[sqlx::test(migrations = "../../migrations")]
async fn banks_are_listed_by_name_and_asked_for_once_a_day(pool: PgPool) {
    let (app, shared) = server(pool).await;
    let (alex, _) = two_users(&app).await;
    let expected = json!([
        { "name": "another bank", "country": "PT", "consent_days": 90, "beta": true },
        { "name": "Example Bank", "country": "PT", "consent_days": 180, "beta": false },
    ]);
    assert_eq!(alex.get("/api/banks?country=PT").await, expected);
    assert_eq!(alex.get("/api/banks?country=pt").await, expected);
    assert_eq!(
        shared.lock().unwrap().calls,
        [r#"GET /aspsps [("country", "PT"), ("psu_type", "personal"), ("service", "AIS")]"#]
    );
    let status = alex
        .refused(
            Method::GET,
            "/api/banks?country=Portugal",
            None,
            "country_invalid",
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let status = alex
        .refused(
            Method::POST,
            "/api/connections",
            Some(json!({ "bank": "No Such Bank", "country": "PT" })),
            "bank_unknown",
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // Only for someone signed in.
    let answer = call(&app, Method::GET, "/api/banks?country=PT", None, None).await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_server_without_credentials_connects_no_bank(pool: PgPool) {
    let state = AppState::new(pool);
    state.setup.set("K7QM-4TPA");
    let app = app(state);
    let (alex, _) = two_users(&app).await;
    let status = alex
        .refused(
            Method::GET,
            "/api/banks?country=PT",
            None,
            "open_banking_off",
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(alex.get("/api/connections").await, json!([]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_bank_connects_with_an_account_per_currency(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, rui) = two_users(&app).await;
    let state = alex.start(&shared).await;

    let auth = shared.lock().unwrap().auth.clone();
    assert_eq!(
        auth["aspsp"],
        json!({ "name": "Example Bank", "country": "PT" })
    );
    assert_eq!(auth["psu_type"], "personal");
    assert_eq!(
        auth["redirect_url"],
        "https://rahvo.example.com/api/connections/callback"
    );
    assert!(state.len() >= 43, "a long random state: {state}");
    // Asks for the most the bank allows: 180 days.
    let until: chrono::DateTime<chrono::Utc> = auth["access"]["valid_until"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let days = (until - chrono::Utc::now()).num_hours();
    assert!((180 * 24 - 1..=180 * 24).contains(&days), "{until}");

    let location = alex
        .back(&format!("code=invented-code&state={state}"))
        .await;
    let id = connected(&location);
    settle(&shared).await;
    let calls = shared.lock().unwrap().calls.clone();
    assert_eq!(
        calls[1..4],
        [
            "POST /auth".to_owned(),
            r#"POST /sessions "invented-code""#.to_owned(),
            format!("GET balances {UID_WALLET}"),
        ]
    );
    // Then the first sync, two years back: each bank account once, the
    // wallet's two currencies together, every page.
    let from = days_ago(730);
    let mut synced = calls[4..].to_vec();
    synced.sort();
    let mut expected = vec![
        format!("GET balances {UID_DAILY}"),
        format!("GET balances {UID_SAVINGS}"),
        format!("GET balances {UID_WALLET}"),
        format!("GET transactions {UID_DAILY} from {from} page 0"),
        format!("GET transactions {UID_DAILY} from {from} page 1"),
        format!("GET transactions {UID_DAILY} from {from} page 2"),
        format!("GET transactions {UID_SAVINGS} from {from} page 0"),
        format!("GET transactions {UID_WALLET} from {from} page 0"),
    ];
    expected.sort();
    assert_eq!(synced, expected);

    let accounts = alex.accounts().await;
    assert_eq!(
        names(&accounts),
        [
            ("Daily".into(), "checking".into(), "EUR".into()),
            (
                "Example Bank ··0154 EUR".into(),
                "checking".into(),
                "EUR".into()
            ),
            (
                "Example Bank ··0154 USD".into(),
                "checking".into(),
                "USD".into()
            ),
            ("Savings account".into(), "savings".into(), "EUR".into()),
        ]
    );
    for account in &accounts {
        assert_eq!(account["connection_id"], id.as_str());
        assert_eq!(account["by_hand"], false);
        assert_eq!(account["tracked"], true);
    }
    let daily = accounts.iter().find(|a| a["name"] == "Daily").unwrap();
    assert_eq!(daily["iban"], "PT50000000000000000000001");

    let connections = alex.get("/api/connections").await;
    assert_eq!(connections.as_array().unwrap().len(), 1);
    let connection = &connections[0];
    assert_eq!(connection["id"], id.as_str());
    assert_eq!(connection["institution"], "Example Bank");
    assert_eq!(connection["country"], "PT");
    assert_eq!(connection["status"], "active");
    assert_eq!(connection["consent_expires_at"], "2027-06-16T10:00:00Z");

    // The session and the uids are kept encrypted, and never answered.
    let everything = format!("{accounts:?} {connections}");
    for secret in [SESSION, UID_DAILY, UID_SAVINGS, UID_WALLET] {
        assert!(!everything.contains(secret), "{secret} in an answer");
    }
    let sealed: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT session_sealed FROM connections
         UNION ALL SELECT uid_sealed FROM accounts",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(sealed.len(), 5);
    for sealed in sealed {
        let text = String::from_utf8_lossy(&sealed);
        assert!(!text.contains("aaaaaaaa") && !text.contains("bbbbbbbb"));
    }

    // Nobody else sees them.
    assert_eq!(rui.get("/api/accounts").await, json!([]));
    assert_eq!(rui.get("/api/connections").await, json!([]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_state_is_used_once_by_the_one_who_started(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, rui) = two_users(&app).await;

    // Rui's browser, with Alex's state: the link went astray.
    let state = alex.start(&shared).await;
    let location = rui.back(&format!("code=c&state={state}")).await;
    assert_eq!(location, "/accounts?bank_error=other_user");
    // Used, even so.
    let location = alex.back(&format!("code=c&state={state}")).await;
    assert_eq!(location, "/accounts?bank_error=expired");

    // Unknown, and too old.
    assert_eq!(
        alex.back("code=c&state=made-up").await,
        "/accounts?bank_error=expired"
    );
    assert_eq!(alex.back("code=c").await, "/accounts?bank_error=expired");
    let state = alex.start(&shared).await;
    sqlx::query("UPDATE connection_starts SET expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        alex.back(&format!("code=c&state={state}")).await,
        "/accounts?bank_error=expired"
    );

    // No cookie (another browser of the same person): the state is enough.
    let state = alex.start(&shared).await;
    let location = back(&app, None, &format!("code=c&state={state}")).await;
    connected(&location);
    settle(&shared).await;

    assert!(
        !shared
            .lock()
            .unwrap()
            .calls
            .iter()
            .any(|call| call.starts_with("DELETE")),
        "nothing to end"
    );
    let made: i64 = sqlx::query_scalar("SELECT count(*) FROM connections")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(made, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_failure_leaves_no_connection_behind(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, _) = two_users(&app).await;

    // Cancelled at the bank.
    let state = alex.start(&shared).await;
    let location = alex
        .back(&format!(
            "error=access_denied&error_description=No&state={state}"
        ))
        .await;
    assert_eq!(location, "/accounts?bank_error=cancelled");

    // The bank's own code, when it is a plain one.
    let state = alex.start(&shared).await;
    let location = alex
        .back(&format!("error=server_error&state={state}"))
        .await;
    assert_eq!(location, "/accounts?bank_error=refused&reason=server_error");

    // The code is refused.
    shared.lock().unwrap().session = None;
    let state = alex.start(&shared).await;
    let location = alex.back(&format!("code=old&state={state}")).await;
    assert_eq!(
        location,
        "/accounts?bank_error=refused&reason=WRONG_AUTH_CODE"
    );

    // A consent with no account that can be read: the session is ended.
    shared.lock().unwrap().session = Some(session(json!([accounts()[3].clone()])));
    let state = alex.start(&shared).await;
    let location = alex.back(&format!("code=c&state={state}")).await;
    assert_eq!(location, "/accounts?bank_error=no_accounts");
    assert_eq!(
        shared.lock().unwrap().calls.last().unwrap(),
        &format!("DELETE /sessions/{SESSION}")
    );

    assert_eq!(alex.get("/api/connections").await, json!([]));
    assert_eq!(alex.get("/api/accounts").await, json!([]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_same_bank_account_comes_back_to_the_same_row(pool: PgPool) {
    let (app, shared) = server(pool).await;
    let (alex, _) = two_users(&app).await;
    let state = alex.start(&shared).await;
    connected(&alex.back(&format!("code=c&state={state}")).await);
    settle(&shared).await;
    let mut before = alex.accounts().await;

    let state = alex.start(&shared).await;
    let second = connected(&alex.back(&format!("code=c&state={state}")).await);
    settle(&shared).await;
    let mut after = alex.accounts().await;
    assert_eq!(after.len(), 4);
    let id = |a: &Value| a["id"].as_str().unwrap().to_owned();
    before.sort_by_key(id);
    after.sort_by_key(id);
    for (before, after) in before.iter().zip(&after) {
        assert_eq!(before["id"], after["id"]);
        assert_eq!(after["connection_id"], second.as_str());
    }
    // The first connection is left without accounts: it is gone, and asks for
    // no renewal.
    let connections = alex.get("/api/connections").await;
    assert_eq!(connections.as_array().unwrap().len(), 1);
    assert_eq!(connections[0]["id"], second.as_str());
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_account_is_renamed_retyped_and_untracked(pool: PgPool) {
    let (app, shared) = server(pool).await;
    let (alex, rui) = two_users(&app).await;
    let state = alex.start(&shared).await;
    connected(&alex.back(&format!("code=c&state={state}")).await);
    settle(&shared).await;
    let accounts = alex.accounts().await;
    let wallet = accounts.iter().find(|a| a["currency"] == "USD").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("/api/accounts/{wallet}");

    let body = json!({ "name": "  Dollars jar ", "kind": "savings", "tracked": false });
    let (status, answer) = alex.try_to(Method::PATCH, &path, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["name"], "Dollars jar");
    assert_eq!(answer["kind"], "savings");
    assert_eq!(answer["tracked"], false);
    // What isn't said stays.
    let (_, answer) = alex
        .try_to(Method::PATCH, &path, Some(json!({ "tracked": true })))
        .await;
    assert_eq!(
        (&answer["name"], &answer["kind"], &answer["tracked"]),
        (&json!("Dollars jar"), &json!("savings"), &json!(true))
    );

    alex.refused(
        Method::PATCH,
        &path,
        Some(json!({ "name": " " })),
        "name_missing",
    )
    .await;
    let status = rui
        .refused(
            Method::PATCH,
            &path,
            Some(json!({ "tracked": false })),
            "not_found",
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// The bank shares a credit card: its limit and the end of its number come with
/// it, and nothing more of the number.
#[sqlx::test(migrations = "../../migrations")]
async fn a_card_comes_as_a_credit_card(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, _) = two_users(&app).await;
    let new = json!({ "name": "Gold by hand", "kind": "credit_card", "currency": "EUR",
                      "card": { "credit_limit_minor": 100, "closing_day": 27, "due_day": 10,
                                "pays_from": null } });
    let (status, by_hand) = alex.try_to(Method::POST, "/api/accounts", Some(new)).await;
    assert_eq!(status, StatusCode::CREATED, "{by_hand}");

    let uid = "aaaaaaaa-0000-4000-8000-000000000004";
    shared.lock().unwrap().session = Some(session(json!([{
        "uid": uid,
        "identification_hash": "aW52ZW50ZWQtY2FyZA",
        "account_id": { "other": { "identification": "522185******4021",
                                   "scheme_name": "CPAN" } },
        "product": "Gold",
        "currency": "EUR",
        "cash_account_type": "CARD",
        "credit_limit": { "currency": "EUR", "amount": "2000.00" },
    }])));
    let mut bought = sent(Some("C-1"), "BOOK", 1, "-12.40", "Pharmacy");
    bought["transaction_date"] = json!(days_ago(3));
    shared
        .lock()
        .unwrap()
        .transactions
        .insert(uid.to_owned(), vec![bought]);
    let state = alex.start(&shared).await;
    connected(&alex.back(&format!("code=c&state={state}")).await);
    settle(&shared).await;

    let accounts = alex.accounts().await;
    let gold = accounts.iter().find(|a| a["name"] == "Gold").unwrap();
    assert_eq!(gold["kind"], "credit_card");
    assert_eq!(gold["by_hand"], false);
    assert_eq!(gold["card"]["number_end"], "4021");
    assert_eq!(gold["card"]["bank_limit_minor"], 200_000);
    assert_eq!(gold["card"]["settings"]["credit_limit_minor"], Value::Null);
    assert_eq!(gold["card"]["settings"]["closing_day"], Value::Null);
    // Early in a month, the purchase is in the one before.
    let month = format!("/api/month?today={}&period={}", today(), days_ago(3));
    let (_, month) = alex.try_to(Method::GET, &month, None).await;
    let spent = &month["month"]["unplanned"][0];
    assert_eq!(spent["booked_on"], days_ago(3), "the day of the purchase");

    // The one kept by hand until now takes it in, and keeps its days and its limit.
    let merge = format!("/api/accounts/{}/merge", gold["id"].as_str().unwrap());
    let body = json!({ "manual_account_id": by_hand["id"] });
    let (status, merged) = alex.try_to(Method::POST, &merge, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{merged}");
    assert_eq!(merged["name"], "Gold by hand");
    assert_eq!(merged["card"]["number_end"], "4021");
    assert_eq!(merged["card"]["bank_limit_minor"], 200_000);
    assert_eq!(merged["card"]["settings"]["credit_limit_minor"], 100);
    assert_eq!(merged["card"]["settings"]["closing_day"], 27);
}

/// Issue #107: a bank whose balance has only what it billed, and that sends a
/// hundredth of the limit. With instalments to come, the card said "you owe
/// 0.00, limit 20.00".
#[sqlx::test(migrations = "../../migrations")]
async fn a_card_the_bank_says_owes_nothing_still_has_its_instalments(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, _) = two_users(&app).await;
    let uid = "aaaaaaaa-0000-4000-8000-000000000005";
    let offered = session(json!([{
        "uid": uid,
        "identification_hash": "aW52ZW50ZWQtY2FyZC0y",
        "account_id": { "other": { "identification": "522185******4022",
                                   "scheme_name": "CPAN" } },
        "product": "Blue",
        "currency": "EUR",
        "cash_account_type": "CARD",
        // Of a card with a limit of 2,000.00.
        "credit_limit": { "currency": "EUR", "amount": "20.00" },
    }]));
    let balance = |kind: &str, amount: &str| {
        json!({ "name": kind, "balance_type": kind, "reference_date": days_ago(0),
                "balance_amount": { "currency": "EUR", "amount": amount } })
    };
    {
        let mut bank = shared.lock().unwrap();
        bank.session = Some(offered);
        bank.also = Some("ActivoBank");
        bank.transactions.insert(
            uid.to_owned(),
            vec![sent(Some("B-1"), "BOOK", 2, "-600.00", "Sofa")],
        );
        bank.balances.insert(
            uid.to_owned(),
            json!([balance("ITAV", "20.00"), balance("CLBD", "0.00")]),
        );
    }
    let state = alex.start_at("ActivoBank", &shared).await;
    connected(&alex.back(&format!("code=c&state={state}")).await);
    settle(&shared).await;

    let blue = alex.accounts().await.remove(0);
    assert_eq!(
        blue["balance_minor"], 0,
        "the record keeps what the bank said"
    );
    assert_eq!(blue["card"]["bank_limit_minor"], 200_000);
    let id = blue["id"].as_str().unwrap().to_owned();

    // It closes in some days, so the first of the six is on the open statement.
    let closing = Utc::now().date_naive() + Days::new(5);
    let due = closing + Days::new(10);
    let settings = json!({ "credit_limit_minor": 150_000, "closing_day": closing.day(),
                           "due_day": due.day(), "pays_from": null });
    let path = format!("/api/cards/{id}");
    let (status, set) = alex
        .try_to(Method::PUT, &path, Some(settings.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{set}");
    let view = format!("{path}?today={}", today());
    let (_, before) = alex.try_to(Method::GET, &view, None).await;
    let sofa = before["shown"]["lines"][0]["id"].clone();
    let split = json!({ "transaction_id": sofa, "count": 6, "first_statement": null,
                        "total_minor": null });
    let split_path = format!("/api/instalments?today={}", today());
    let (status, plan) = alex.try_to(Method::POST, &split_path, Some(split)).await;
    assert_eq!(status, StatusCode::CREATED, "{plan}");

    let owed = json!({ "total_minor": 60_000, "closed_minor": 0, "open_minor": 10_000,
                       "to_come_minor": 50_000 });
    let (_, card) = alex.try_to(Method::GET, &view, None).await;
    assert_eq!(card["owed"], owed);
    let list = format!("/api/cards?today={}", today());
    let (_, cards) = alex.try_to(Method::GET, &list, None).await;
    assert_eq!(cards[0]["owed"], owed);

    // The bank says its limit again: the one typed stays, until it is taken off.
    let state = alex.start_at("ActivoBank", &shared).await;
    connected(&alex.back(&format!("code=c&state={state}")).await);
    settle(&shared).await;
    let blue = alex.accounts().await.remove(0);
    assert_eq!(blue["card"]["settings"]["credit_limit_minor"], 150_000);
    assert_eq!(blue["card"]["bank_limit_minor"], 200_000);
    let mut back = settings;
    back["credit_limit_minor"] = Value::Null;
    let (_, blue) = alex.try_to(Method::PUT, &path, Some(back)).await;
    assert_eq!(blue["card"]["settings"]["credit_limit_minor"], Value::Null);
    assert_eq!(blue["card"]["bank_limit_minor"], 200_000);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_account_kept_by_hand_merges_into_the_connected_one(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, rui) = two_users(&app).await;
    let add = |name: &'static str, currency: &'static str| {
        let alex = &alex;
        async move {
            let body = json!({ "name": name, "kind": "checking", "currency": currency });
            let (status, answer) = alex.try_to(Method::POST, "/api/accounts", Some(body)).await;
            assert_eq!(status, StatusCode::CREATED, "{answer}");
            answer["id"].as_str().unwrap().to_owned()
        }
    };
    let by_hand = add("BPI by hand", "EUR").await;
    let dollars = add("Dollars by hand", "USD").await;
    let body = json!({
        "account_id": by_hand,
        "booked_on": "2026-12-01",
        "amount_minor": -4_500,
        "description": "Groceries",
        "counterparty_name": null,
        "plan_item_id": null,
    });
    let (status, written) = alex
        .try_to(Method::POST, "/api/transactions", Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{written}");

    let state = alex.start(&shared).await;
    let connection = connected(&alex.back(&format!("code=c&state={state}")).await);
    settle(&shared).await;
    let accounts = alex.accounts().await;
    let synced = |name: &str| {
        accounts.iter().find(|a| a["name"] == name).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let daily = synced("Daily");
    let savings = synced("Savings account");
    let merge = |into: &str| format!("/api/accounts/{into}/merge");

    // What can't be merged.
    alex.refused(
        Method::POST,
        &merge(&daily),
        Some(json!({ "manual_account_id": dollars })),
        "currency_differs",
    )
    .await;
    alex.refused(
        Method::POST,
        &merge(&daily),
        Some(json!({ "manual_account_id": savings })),
        "account_not_by_hand",
    )
    .await;
    alex.refused(
        Method::POST,
        &merge(&by_hand),
        Some(json!({ "manual_account_id": daily })),
        "account_not_connected",
    )
    .await;
    rui.refused(
        Method::POST,
        &merge(&daily),
        Some(json!({ "manual_account_id": by_hand })),
        "not_found",
    )
    .await;
    // The bank's account already has a history of its own: what came from the
    // bank was sorted there.
    let sorted: String = sqlx::query_scalar(
        "INSERT INTO transactions (user_id, account_id, currency, source, provider_tx_id,
                                   booked_on, amount_minor)
         SELECT user_id, id, currency, 'import', 'invented-1', '2026-12-02', -100
         FROM accounts WHERE id = $1::uuid
         RETURNING id::text",
    )
    .bind(&savings)
    .fetch_one(&pool)
    .await
    .unwrap();
    let (status, answer) = alex
        .try_to(
            Method::PUT,
            &format!("/api/transactions/{sorted}/flow"),
            Some(json!({ "flow": "transfer" })),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    let other = add("Savings by hand", "EUR").await;
    alex.refused(
        Method::POST,
        &merge(&savings),
        Some(json!({ "manual_account_id": other })),
        "account_has_history",
    )
    .await;

    let body = json!({ "manual_account_id": by_hand });
    let (status, merged) = alex.try_to(Method::POST, &merge(&daily), Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{merged}");
    assert_eq!(merged["id"], by_hand.as_str());
    assert_eq!(merged["name"], "BPI by hand");
    assert_eq!(merged["by_hand"], false);
    assert_eq!(merged["connection_id"], connection.as_str());
    assert_eq!(merged["iban"], "PT50000000000000000000001");

    let accounts = alex.accounts().await;
    assert!(
        accounts.iter().all(|a| a["id"] != daily.as_str()),
        "the empty one went"
    );
    // What was written by hand stays, on the same account.
    let kept: String =
        sqlx::query_scalar("SELECT account_id::text FROM transactions WHERE id = $1::uuid")
            .bind(written["id"].as_str().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(kept, by_hand);
    // And what the first sync brought, with it.
    let imported = |pool: PgPool, account: String| async move {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM transactions WHERE account_id = $1::uuid AND source = 'import'",
        )
        .bind(account)
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    assert_eq!(imported(pool.clone(), by_hand.clone()).await, 4);
    let by_hand_now = alex.accounts().await;
    let by_hand_now = by_hand_now
        .iter()
        .find(|a| a["id"] == by_hand.as_str())
        .unwrap();
    assert_eq!(by_hand_now["transactions"], 5);
    assert_eq!(by_hand_now["pending"], 1);
    assert_eq!(by_hand_now["balance_minor"], 1_000);
    assert_eq!(by_hand_now["history_start"], days_ago(3));

    // The bank account comes back to it on the next connection, and the same
    // transactions don't come twice.
    let state = alex.start(&shared).await;
    connected(&alex.back(&format!("code=c&state={state}")).await);
    settle(&shared).await;
    let accounts = alex.accounts().await;
    assert!(
        accounts.iter().all(|a| a["name"] != "Daily"),
        "no second Daily"
    );
    assert!(accounts.iter().any(|a| a["id"] == by_hand.as_str()));
    assert_eq!(imported(pool.clone(), by_hand.clone()).await, 4);
}

/// Connects Example Bank for `alex` and waits for its first sync; returns the
/// connection and the id of the account named Daily.
async fn connect(alex: &User<'_>, shared: &Shared) -> (String, String) {
    let state = alex.start(shared).await;
    let connection = connected(&alex.back(&format!("code=c&state={state}")).await);
    settle(shared).await;
    let daily = alex
        .accounts()
        .await
        .iter()
        .find(|a| a["name"] == "Daily")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    (connection, daily)
}

fn run_of<'a>(runs: &'a Value, account: &str) -> &'a Value {
    runs.as_array()
        .unwrap()
        .iter()
        .find(|run| run["account_id"] == account)
        .unwrap_or_else(|| panic!("no run of {account}: {runs}"))
}

fn counts(run: &Value) -> [&Value; 5] {
    [
        &run["received"],
        &run["inserted"],
        &run["known"],
        &run["pending"],
        &run["unread"],
    ]
}

/// Lets a person sync again at once, and the scheduler too.
async fn forget_last_syncs(pool: &PgPool) {
    sqlx::query("UPDATE connections SET on_demand_at = NULL, scheduled_at = NULL")
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_transaction_comes_once_however_often_the_bank_syncs(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, rui) = two_users(&app).await;
    let (connection, daily) = connect(&alex, &shared).await;
    let runs_path = format!("/api/connections/{connection}/runs");
    let sync_path = format!("/api/connections/{connection}/sync");

    // The first sync: a run per account, two years back.
    let runs = alex.get(&runs_path).await;
    assert_eq!(runs.as_array().unwrap().len(), 4, "{runs}");
    let first = run_of(&runs, &daily);
    assert_eq!(first["trigger"], "first");
    assert_eq!(first["date_from"], days_ago(730));
    assert_eq!(first["date_to"], today().to_string());
    assert_eq!(first["error"], Value::Null);
    // Four booked and one pending; the dollars and the broken one can't go on
    // a euro account; the cancelled one is no money that moved.
    assert_eq!(
        counts(first),
        [&json!(5), &json!(4), &json!(0), &json!(1), &json!(2)]
    );
    assert_eq!(
        first["balance_off_minor"],
        Value::Null,
        "nothing to compare with"
    );

    let transactions = alex.get("/api/transactions").await;
    let mut daily_transactions: Vec<(String, i64, bool)> = transactions
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["account_id"] == daily.as_str())
        .map(|t| {
            (
                t["description"].as_str().unwrap().to_owned(),
                t["amount_minor"].as_i64().unwrap(),
                t["manual"].as_bool().unwrap(),
            )
        })
        .collect();
    daily_transactions.sort();
    assert_eq!(
        daily_transactions,
        [
            ("Coffee".to_owned(), -180, false),
            ("Coffee".to_owned(), -180, false),
            ("Groceries".to_owned(), -1_230, false),
            ("Refund".to_owned(), 10_000, false),
        ]
    );
    let account = |accounts: Vec<Value>| {
        accounts
            .into_iter()
            .find(|a| a["id"] == daily.as_str())
            .unwrap()
    };
    let before = account(alex.accounts().await);
    assert_eq!(before["pending"], 1);
    assert_eq!(before["history_start"], days_ago(3));
    assert_eq!(before["balance_minor"], 1_000, "the bank's booked balance");
    let connections = alex.get("/api/connections").await;
    assert_eq!(connections[0]["status"], "active");
    assert_eq!(connections[0]["last_error"], Value::Null);
    assert!(connections[0]["synced_at"].is_string());
    assert_eq!(connections[0]["sync_again_at"], Value::Null);
    // The pending one counts, as an estimate, in what is free now.
    let month = alex.get("/api/month").await;
    assert_eq!(month["month"]["cascade"]["pending_count"], 1, "{month}");
    assert_eq!(month["month"]["cascade"]["pending_minor"], 4_210);

    // Synced again by hand: from ten days before the last booked one, and
    // nothing new.
    let (status, runs) = alex.try_to(Method::POST, &sync_path, None).await;
    assert_eq!(status, StatusCode::OK, "{runs}");
    assert_eq!(runs.as_array().unwrap().len(), 8);
    let again = run_of(&runs, &daily);
    assert_eq!(again["trigger"], "on_demand");
    assert_eq!(again["date_from"], days_ago(11));
    assert_eq!(
        counts(again),
        [&json!(5), &json!(0), &json!(4), &json!(1), &json!(2)]
    );
    let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM pending_transactions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(pending, 1, "the pending one is replaced, not added");
    assert_eq!(alex.get("/api/transactions").await, transactions);

    // At most every 15 minutes, and only one's own.
    let (status, answer) = alex.try_to(Method::POST, &sync_path, None).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_error(&answer, "sync_too_soon");
    assert!(alex.get("/api/connections").await[0]["sync_again_at"].is_string());
    let status = rui
        .refused(Method::POST, &sync_path, None, "not_found")
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    rui.refused(Method::GET, &runs_path, None, "not_found")
        .await;

    // The pending one was booked, and a balance a few days old was off: the
    // derived balance is checked against the one the bank gives.
    {
        let mut bank = shared.lock().unwrap();
        let movements = bank.transactions.get_mut(UID_DAILY).unwrap();
        movements[4] = sent(Some("E-4"), "BOOK", 0, "-42.10", "Hotel");
    }
    sqlx::query("UPDATE balance_snapshots SET reference_date = $1::date")
        .bind(days_ago(5))
        .execute(&pool)
        .await
        .unwrap();
    forget_last_syncs(&pool).await;
    let open = shared.lock().unwrap().open.clone().unwrap();
    assert_eq!(rahvo_api::sync::scheduled(&pool, &open).await.unwrap(), 1);
    let runs = alex.get(&runs_path).await;
    let scheduled = run_of(&runs, &daily);
    assert_eq!(scheduled["trigger"], "scheduled");
    assert_eq!(
        counts(scheduled),
        [&json!(5), &json!(1), &json!(4), &json!(0), &json!(2)]
    );
    // 10.00, and 10.00 five days ago with what came since: 10.00 − 12.30 −
    // 1.80 − 1.80 + 100.00 − 42.10.
    assert_eq!(
        scheduled["balance_off_minor"],
        1_000 - (1_000 + 4_200 - 1_230 - 180 - 180 + 10_000 - 4_210 - 4_200)
    );
    let after = account(alex.accounts().await);
    assert_eq!(after["pending"], 0);
    assert_eq!(after["balance_off_minor"], scheduled["balance_off_minor"]);
    // Not due again in the same slot.
    assert_eq!(rahvo_api::sync::scheduled(&pool, &open).await.unwrap(), 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_sync_matches_what_moved_between_the_accounts(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, _) = two_users(&app).await;
    let mut out = sent(Some("T-1"), "BOOK", 2, "-50.00", "Monthly saving");
    out["creditor_account"] = json!({ "iban": "PT50000000000000000000002" });
    let bring = |uid: &str, movements: Vec<Value>| {
        let mut bank = shared.lock().unwrap();
        bank.transactions.insert(uid.to_owned(), movements);
    };
    bring(UID_DAILY, vec![out]);
    bring(
        UID_SAVINGS,
        vec![sent(Some("T-0"), "BOOK", 9, "1.00", "Interest")],
    );
    let (connection, daily) = connect(&alex, &shared).await;

    let left = async || {
        let transactions = alex.get("/api/transactions").await;
        transactions
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["account_id"] == daily.as_str())
            .unwrap()
            .clone()
    };
    // It left for a synced account: on its way, and already a saving.
    let before = left().await;
    assert_eq!(before["flow"], "saving");
    assert_eq!(before["transfer"]["in_transit"], true);
    assert_eq!(before["transfer"]["transaction_id"], Value::Null);

    // The next sync brings the other side.
    bring(
        UID_SAVINGS,
        vec![
            sent(Some("T-0"), "BOOK", 9, "1.00", "Interest"),
            sent(Some("T-2"), "BOOK", 1, "50.00", "Monthly saving"),
        ],
    );
    forget_last_syncs(&pool).await;
    let path = format!("/api/connections/{connection}/sync");
    let (status, answer) = alex.try_to(Method::POST, &path, None).await;
    assert!(status.is_success(), "{answer}");
    settle(&shared).await;
    let after = left().await;
    assert_eq!(after["flow"], "saving");
    assert_eq!(after["transfer"]["in_transit"], false);
    assert_eq!(after["transfer"]["booked_on"], days_ago(1));
    assert!(after["transfer"]["transaction_id"].is_string());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_sync_that_fails_says_why_and_keeps_what_it_had(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, _) = two_users(&app).await;
    let (connection, daily) = connect(&alex, &shared).await;
    let sync_path = format!("/api/connections/{connection}/sync");
    let sync = || async {
        forget_last_syncs(&pool).await;
        let (status, runs) = alex.try_to(Method::POST, &sync_path, None).await;
        (status, runs)
    };
    let refuse = |answer: Option<(StatusCode, &'static str)>| {
        shared.lock().unwrap().refuse = answer;
    };
    let connection_now = || async { alex.get("/api/connections").await[0].clone() };
    let asked = || {
        shared
            .lock()
            .unwrap()
            .calls
            .iter()
            .filter(|call| call.starts_with("GET transactions"))
            .count()
    };
    let imported: i64 = sqlx::query_scalar("SELECT count(*) FROM transactions")
        .fetch_one(&pool)
        .await
        .unwrap();

    // Too many calls: the account waits for the next slot, and the
    // connection is not failing.
    refuse(Some((
        StatusCode::TOO_MANY_REQUESTS,
        "ASPSP_RATE_LIMIT_EXCEEDED",
    )));
    let (status, runs) = sync().await;
    assert_eq!(status, StatusCode::OK, "{runs}");
    assert_eq!(run_of(&runs, &daily)["error"], "rate_limited");
    let now = connection_now().await;
    assert_eq!(
        (&now["status"], &now["last_error"]),
        (&json!("active"), &Value::Null)
    );
    refuse(None);
    let before = asked();
    let (_, runs) = sync().await;
    assert_eq!(run_of(&runs, &daily)["error"], "paused");
    assert_eq!(asked(), before, "the bank is left alone");
    sqlx::query("UPDATE accounts SET paused_until = NULL")
        .execute(&pool)
        .await
        .unwrap();

    // A bank that fails: said at once, an error after a day of it.
    refuse(Some((StatusCode::BAD_GATEWAY, "ASPSP_ERROR")));
    let (_, runs) = sync().await;
    assert_eq!(run_of(&runs, &daily)["error"], "network");
    let now = connection_now().await;
    assert_eq!(
        (&now["status"], &now["last_error"]),
        (&json!("active"), &json!("network"))
    );
    sqlx::query("UPDATE connections SET failing_since = now() - interval '25 hours'")
        .execute(&pool)
        .await
        .unwrap();
    sync().await;
    assert_eq!(connection_now().await["status"], "error");
    // And fine again once it works.
    refuse(None);
    sync().await;
    let now = connection_now().await;
    assert_eq!(
        (&now["status"], &now["last_error"]),
        (&json!("active"), &Value::Null)
    );

    // The person ended the access at the bank: nothing to sync until the bank
    // is connected again.
    refuse(Some((StatusCode::UNAUTHORIZED, "EXPIRED_SESSION")));
    let before = asked();
    let (_, runs) = sync().await;
    // The session is the connection's: the first account to hear it ended
    // says so, and the others aren't asked.
    assert_eq!(runs[0]["error"], "session_ended", "{runs}");
    assert_eq!(asked(), before + 1);
    let now = connection_now().await;
    assert_eq!(
        (&now["status"], &now["last_error"]),
        (&json!("revoked"), &json!("session_ended"))
    );
    let (status, answer) = sync().await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_error(&answer, "connection_ended");

    // Nothing was lost on the way.
    let still: i64 = sqlx::query_scalar("SELECT count(*) FROM transactions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(still, imported);
}

/// The days since which Daily's transactions were asked for, call by call.
fn asked_since(shared: &Shared) -> Vec<String> {
    let start = format!("GET transactions {UID_DAILY} from ");
    let bank = shared.lock().unwrap();
    bank.calls
        .iter()
        .filter_map(|call| call.strip_prefix(&start)?.strip_suffix(" page 0"))
        .map(str::to_owned)
        .collect()
}

/// Issue #103: a bank that gives long history only while the person is there
/// refused the first sync, and gave the same days to "Sync now".
#[sqlx::test(migrations = "../../migrations")]
async fn the_first_sync_says_the_person_is_there(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, _) = two_users(&app).await;
    shared.lock().unwrap().gives =
        Some(|asked| asked.person.as_deref() == Some("203.0.113.7") || asked.from >= days_ago(89));
    let state = alex.start(&shared).await;
    let answer = call_with(
        &app,
        Method::GET,
        &format!("/api/connections/callback?code=c&state={state}"),
        &[
            ("cookie", alex.cookie.as_str()),
            ("x-forwarded-for", "203.0.113.7"),
            ("user-agent", "Invented/1.0"),
        ],
        None,
    )
    .await;
    let connection = connected(answer.headers["location"].to_str().unwrap());
    settle(&shared).await;

    assert_eq!(asked_since(&shared), [days_ago(730)], "asked once");
    let runs = alex
        .get(&format!("/api/connections/{connection}/runs"))
        .await;
    for run in runs.as_array().unwrap() {
        assert_eq!(run["error"], Value::Null, "{run}");
        assert_eq!(run["date_from"], days_ago(730));
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_first_sync_lets_enable_banking_find_the_banks_limit(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, _) = two_users(&app).await;
    shared.lock().unwrap().gives = Some(|asked| asked.longest || asked.from >= days_ago(89));
    let (connection, daily) = connect(&alex, &shared).await;
    assert_eq!(asked_since(&shared), [days_ago(730)]);

    // The next one asks for its few days as they are.
    shared.lock().unwrap().gives = Some(|asked| !asked.longest);
    let sync = format!("/api/connections/{connection}/sync");
    let (_, runs) = alex.try_to(Method::POST, &sync, None).await;
    assert_eq!(run_of(&runs, &daily)["error"], Value::Null, "{runs}");
    assert_eq!(asked_since(&shared), [days_ago(730), days_ago(11)]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_refused_period_is_asked_again_shorter(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, _) = two_users(&app).await;
    shared.lock().unwrap().gives = Some(|asked| asked.from >= days_ago(90));
    let (connection, daily) = connect(&alex, &shared).await;

    assert_eq!(
        asked_since(&shared),
        [days_ago(730), days_ago(365), days_ago(89)]
    );
    let runs_path = format!("/api/connections/{connection}/runs");
    let runs = alex.get(&runs_path).await;
    let first = run_of(&runs, &daily);
    assert_eq!(first["error"], Value::Null, "{first}");
    assert_eq!(first["date_from"], days_ago(89), "the days it was given");
    assert_eq!(first["inserted"], 4);
    let accounts = alex.accounts().await;
    assert_eq!(named(&accounts, "Daily")["transactions"], 4);
    let connections = alex.get("/api/connections").await;
    assert_eq!(connections[0]["last_error"], Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_period_the_bank_never_gives_is_not_blamed_on_it(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, _) = two_users(&app).await;
    shared.lock().unwrap().gives = Some(|_| false);
    let (connection, daily) = connect(&alex, &shared).await;

    assert_eq!(asked_since(&shared).len(), 4, "it gives up after 30 days");
    let runs_path = format!("/api/connections/{connection}/runs");
    let runs = alex.get(&runs_path).await;
    assert_eq!(run_of(&runs, &daily)["error"], "wrong_period");
    let connections = alex.get("/api/connections").await;
    assert_eq!(connections[0]["last_error"], "wrong_period");
}

/// The bank's next session: Daily under another id and an account Rahvo hasn't
/// seen; Savings and the wallet were not allowed this time.
fn next_session() -> Value {
    let mut daily = accounts()[0].clone();
    daily["uid"] = json!(NEXT_UID_DAILY);
    let joint = json!({
        "uid": NEXT_UID_JOINT,
        "identification_hash": "aW52ZW50ZWQtam9pbnQ",
        "details": "Joint",
        "currency": "EUR",
        "cash_account_type": "CACC",
    });
    let mut next = session(json!([daily, joint]));
    next["session_id"] = json!(NEXT_SESSION);
    next["access"]["valid_until"] = json!("2027-12-01T10:00:00+00:00");
    next
}

fn named<'a>(accounts: &'a [Value], name: &str) -> &'a Value {
    accounts
        .iter()
        .find(|a| a["name"] == name)
        .unwrap_or_else(|| panic!("no {name}: {accounts:?}"))
}

impl User<'_> {
    /// Starts renewing `connection` and returns the `state` the bank was given.
    async fn renew(&self, shared: &Shared, connection: &str) -> String {
        let path = format!("/api/connections/{connection}/renew");
        let (status, answer) = self.try_to(Method::POST, &path, None).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        assert!(answer["url"].is_string());
        let auth = shared.lock().unwrap().auth.clone();
        assert_eq!(
            auth["aspsp"],
            json!({ "name": "Example Bank", "country": "PT" })
        );
        auth["state"].as_str().unwrap().to_owned()
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn renewing_keeps_the_accounts_and_catches_up(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, rui) = two_users(&app).await;
    let (connection, daily) = connect(&alex, &shared).await;
    sqlx::query(
        "UPDATE connections SET consent_expires_at = now() + interval '9 days',
                                snoozed_until = now() + interval '1 hour'",
    )
    .execute(&pool)
    .await
    .unwrap();
    // One that failed in the meantime doesn't stop the catch-up.
    sqlx::query("UPDATE accounts SET paused_until = now() + interval '1 hour'")
        .execute(&pool)
        .await
        .unwrap();
    let path = format!("/api/connections/{connection}/renew");
    let status = rui.refused(Method::POST, &path, None, "not_found").await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Cancelled at the bank: all as it was, and the app knows what to try again.
    let state = alex.renew(&shared, &connection).await;
    let location = alex
        .back(&format!("error=access_denied&state={state}"))
        .await;
    assert_eq!(
        location,
        format!("/accounts?bank_error=cancelled&renewing={connection}")
    );
    assert_eq!(alex.get("/api/connections").await[0]["status"], "expiring");

    shared.lock().unwrap().session = Some(next_session());
    let state = alex.renew(&shared, &connection).await;
    let location = alex.back(&format!("code=c&state={state}")).await;
    settle(&shared).await;
    let accounts = alex.accounts().await;
    let joint = named(&accounts, "Joint");
    assert_eq!(
        location,
        format!(
            "/accounts?renewed={connection}&new={}",
            joint["id"].as_str().unwrap()
        )
    );

    let connections = alex.get("/api/connections").await;
    assert_eq!(connections.as_array().unwrap().len(), 1);
    let renewed = &connections[0];
    assert_eq!(renewed["id"], connection.as_str());
    assert_eq!(renewed["status"], "active");
    assert_eq!(renewed["consent_expires_at"], "2027-12-01T10:00:00Z");
    assert_eq!(renewed["warning"], false);

    // The same rows, with what they had; none twice.
    assert_eq!(accounts.len(), 5);
    let same = named(&accounts, "Daily");
    assert_eq!(same["id"], daily.as_str());
    assert_eq!(same["transactions"], 4);
    assert_eq!(same["shared"], true);
    assert_eq!(same["gaps"], json!([]));
    // What the bank no longer shares stays, and says so.
    for name in ["Savings account", "Example Bank ··0154 USD"] {
        let kept = named(&accounts, name);
        assert_eq!(kept["shared"], false, "{name}");
        assert_eq!(kept["connection_id"], connection.as_str());
    }

    let calls = shared.lock().unwrap().calls.clone();
    let ended = calls
        .iter()
        .position(|call| *call == format!("DELETE /sessions/{SESSION}"))
        .expect("the old session is ended");
    let asked: Vec<&String> = calls[ended..]
        .iter()
        .filter(|call| call.contains("transactions") && call.ends_with("page 0"))
        .collect();
    // Daily from its last booked day, and only what the new session shares.
    assert_eq!(
        asked,
        [
            &format!(
                "GET transactions {NEXT_UID_DAILY} from {} page 0",
                days_ago(11)
            ),
            &format!(
                "GET transactions {NEXT_UID_JOINT} from {} page 0",
                days_ago(730)
            ),
        ]
    );
    let runs = alex
        .get(&format!("/api/connections/{connection}/runs"))
        .await;
    assert_eq!(run_of(&runs, &daily)["trigger"], "renewal");
    assert_eq!(
        run_of(&runs, joint["id"].as_str().unwrap())["trigger"],
        "first"
    );
    assert!(!calls.contains(&format!("DELETE /sessions/{NEXT_SESSION}")));
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_access_that_lapsed_says_so_and_leaves_a_gap(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, rui) = two_users(&app).await;
    shared.lock().unwrap().transactions = HashMap::from([(
        UID_DAILY.to_owned(),
        vec![sent(Some("E-1"), "BOOK", 130, "-12.30", "Groceries")],
    )]);
    let (connection, daily) = connect(&alex, &shared).await;
    let now = async || alex.get("/api/connections").await[0].clone();
    assert_eq!(now().await["warning"], false);
    assert_eq!(now().await["stopped_at"], Value::Null);

    // It ended 100 days ago, 20 days after the last sync.
    sqlx::query("UPDATE connections SET consent_expires_at = now() - interval '100 days'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE accounts SET synced_at = now() - interval '120 days'")
        .execute(&pool)
        .await
        .unwrap();
    let lapsed = now().await;
    assert_eq!(lapsed["status"], "expired");
    assert_eq!(lapsed["warning"], true);
    assert_eq!(lapsed["stopped_at"], lapsed["consent_expires_at"]);
    // The bank isn't asked.
    let calls = shared.lock().unwrap().calls.len();
    let sync = format!("/api/connections/{connection}/sync");
    alex.refused(Method::POST, &sync, None, "connection_ended")
        .await;
    assert_eq!(shared.lock().unwrap().calls.len(), calls);

    // Put off for a day, by its owner only.
    let snooze = format!("/api/connections/{connection}/snooze");
    rui.refused(Method::POST, &snooze, None, "not_found").await;
    assert_eq!(now().await["warning"], true);
    let (status, _) = alex.try_to(Method::POST, &snooze, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(now().await["warning"], false);
    sqlx::query("UPDATE connections SET snoozed_until = snoozed_until - interval '1 day'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(now().await["warning"], true);

    // Renewed: the bank goes 90 days back, and says nothing of before.
    {
        let mut bank = shared.lock().unwrap();
        bank.session = Some(next_session());
        bank.transactions = HashMap::from([(
            NEXT_UID_DAILY.to_owned(),
            vec![sent(Some("E-2"), "BOOK", 60, "-5.00", "Bakery")],
        )]);
    }
    let state = alex.renew(&shared, &connection).await;
    alex.back(&format!("code=c&state={state}")).await;
    settle(&shared).await;
    let gap = json!({
        "from": days_ago(120),
        "to": days_ago(91),
        "reason": "consent_lapsed",
    });
    let accounts = alex.accounts().await;
    assert_eq!(named(&accounts, "Daily")["gaps"], json!([gap]));
    assert_eq!(named(&accounts, "Joint")["gaps"], json!([]));
    let month = async |day: u64| {
        let path = format!("/api/month?period={}", days_ago(day));
        alex.get(&path).await["month"]["gaps"].clone()
    };
    let missing = json!([{ "account": "Daily", "from": days_ago(120), "to": days_ago(91) }]);
    assert_eq!(month(100).await, missing);
    assert_eq!(month(0).await, json!([]));
    // An account left out of the month says nothing there.
    let path = format!("/api/accounts/{daily}");
    alex.try_to(Method::PATCH, &path, Some(json!({ "tracked": false })))
        .await;
    let day = days_ago(0);
    let view = alex.get(&format!("/api/month?period={day}")).await;
    assert!(
        !view.to_string().contains("\"account\":\"Daily\""),
        "{view}"
    );

    // The next sync adds no other.
    forget_last_syncs(&pool).await;
    let (status, runs) = alex.try_to(Method::POST, &sync, None).await;
    assert_eq!(status, StatusCode::OK, "{runs}");
    let accounts = alex.accounts().await;
    assert_eq!(named(&accounts, "Daily")["gaps"], json!([gap]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn removing_a_connection_keeps_its_data_until_that_is_deleted_too(pool: PgPool) {
    let (app, shared) = server(pool.clone()).await;
    let (alex, rui) = two_users(&app).await;
    // Cash was kept by hand, with a transaction, and became Daily.
    let body = json!({ "name": "By hand", "kind": "checking", "currency": "EUR" });
    let (_, hand) = alex.try_to(Method::POST, "/api/accounts", Some(body)).await;
    let body = json!({
        "account_id": hand["id"],
        "booked_on": "2026-12-01",
        "amount_minor": -4_500,
        "description": "Written by hand",
        "counterparty_name": null,
        "plan_item_id": null,
    });
    let (status, answer) = alex
        .try_to(Method::POST, "/api/transactions", Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{answer}");
    let (connection, daily) = connect(&alex, &shared).await;
    let merge = format!("/api/accounts/{daily}/merge");
    let body = json!({ "manual_account_id": hand["id"] });
    let (status, answer) = alex.try_to(Method::POST, &merge, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let transactions = alex.get("/api/transactions").await;
    assert_eq!(transactions.as_array().unwrap().len(), 5);

    let path = format!("/api/connections/{connection}");
    let data = format!("{path}/data");
    rui.refused(Method::DELETE, &path, None, "not_found").await;
    rui.refused(Method::DELETE, &data, None, "not_found").await;
    alex.refused(Method::DELETE, &data, None, "connection_in_use")
        .await;

    // The bank doesn't answer: still connected, to try again.
    shared.lock().unwrap().keeps_sessions = true;
    let status = alex
        .refused(Method::DELETE, &path, None, "bank_unavailable")
        .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(alex.get("/api/connections").await[0]["status"], "active");
    shared.lock().unwrap().keeps_sessions = false;

    let (status, _) = alex.try_to(Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(
        shared.lock().unwrap().calls.last().unwrap(),
        &format!("DELETE /sessions/{SESSION}")
    );
    let removed = alex.get("/api/connections").await[0].clone();
    assert_eq!(removed["status"], "revoked");
    assert_eq!(removed["removed"], true);
    assert_eq!(removed["warning"], false, "it was the user's choice");
    assert!(removed["stopped_at"].is_string());
    // The record stays; the secrets don't, nor what was pending.
    assert_eq!(alex.get("/api/transactions").await, transactions);
    let accounts = alex.accounts().await;
    assert_eq!(accounts.len(), 4);
    assert!(accounts.iter().all(|a| a["pending"] == 0));
    let secrets: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(session_sealed) FROM connections)
              + (SELECT count(uid_sealed) FROM accounts)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(secrets, 0);
    let (status, _) = alex.try_to(Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "again changes nothing");
    let open = shared.lock().unwrap().open.clone().unwrap();
    forget_last_syncs(&pool).await;
    assert_eq!(rahvo_api::sync::scheduled(&pool, &open).await.unwrap(), 0);

    // Then its data, with what was said about it. What was written by hand
    // stays, on an account kept by hand again.
    let imported = transactions
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["manual"] == false)
        .unwrap()["id"]
        .as_str()
        .unwrap();
    let flow = format!("/api/transactions/{imported}/flow");
    alex.try_to(Method::PUT, &flow, Some(json!({ "flow": "ignored" })))
        .await;
    let (status, _) = alex.try_to(Method::DELETE, &data, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(alex.get("/api/connections").await, json!([]));
    let accounts = alex.accounts().await;
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0]["id"], hand["id"]);
    assert_eq!(accounts[0]["by_hand"], true);
    let left = alex.get("/api/transactions").await;
    assert_eq!(left.as_array().unwrap().len(), 1);
    assert_eq!(left[0]["description"], "Written by hand");
    let said: i64 = sqlx::query_scalar("SELECT count(*) FROM transaction_flows")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(said, 0);

    // The bank can be connected anew.
    let (_, daily) = connect(&alex, &shared).await;
    assert_ne!(daily, hand["id"].as_str().unwrap());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_removed_connection_can_be_renewed(pool: PgPool) {
    let (app, shared) = server(pool).await;
    let (alex, _) = two_users(&app).await;
    let (connection, daily) = connect(&alex, &shared).await;
    let path = format!("/api/connections/{connection}");
    alex.try_to(Method::DELETE, &path, None).await;

    shared.lock().unwrap().session = Some(next_session());
    let state = alex.renew(&shared, &connection).await;
    alex.back(&format!("code=c&state={state}")).await;
    settle(&shared).await;
    let back = alex.get("/api/connections").await[0].clone();
    assert_eq!(back["status"], "active");
    assert_eq!(back["removed"], false);
    assert_eq!(back["stopped_at"], Value::Null);
    let accounts = alex.accounts().await;
    assert_eq!(named(&accounts, "Daily")["id"], daily.as_str());
}
