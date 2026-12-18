//! Connecting a bank (spec 02), against Postgres (see `db.rs` for
//! `DATABASE_URL`) and a pretend Enable Banking. The banks, people and
//! accounts are invented.

mod common;

use std::sync::{Arc, Mutex};

use aws_lc_rs::{
    encoding::{AsDer, Pkcs8V1Der},
    rsa::{KeyPair, KeySize},
};
use axum::{
    Json, Router,
    extract::{Path, Query},
    http::{Method, StatusCode},
    routing::{delete, get, post},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use common::{assert_error, call};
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

/// What the pretend Enable Banking was asked, and what it answers.
#[derive(Default)]
struct Bank {
    calls: Vec<String>,
    /// The last `POST /auth` body.
    auth: Value,
    /// What `POST /sessions` answers: `None` for an error.
    session: Option<Value>,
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

/// Enable Banking, pretend, on a port of its own.
async fn pretend_bank() -> (String, Shared) {
    let shared: Shared = Arc::new(Mutex::new(Bank {
        session: Some(session(accounts())),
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
                    Json(json!({ "aspsps": [
                        { "name": "Example Bank", "country": "PT", "logo": "https://bank.example.com/logo.png", "maximum_consent_validity": 15_552_000, "beta": false },
                        { "name": "another bank", "country": "PT", "logo": "https://bank.example.com/logo.png", "maximum_consent_validity": 7_776_000, "beta": true },
                    ] }))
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
                    Json(json!({ "message": "OK" }))
                }
            }),
        )
        .route(
            "/accounts/{uid}/balances",
            get({
                let shared = shared.clone();
                move |Path(uid): Path<String>| async move {
                    seen(&shared, format!("GET balances {uid}"));
                    Json(json!({ "balances": [
                        { "name": "EUR", "balance_amount": { "currency": "EUR", "amount": "10.00" }, "balance_type": "CLBD" },
                        { "name": "USD", "balance_amount": { "currency": "USD", "amount": "20.00" }, "balance_type": "CLBD" },
                        { "name": "EUR", "balance_amount": { "currency": "EUR", "amount": "10.00" }, "balance_type": "ITAV" },
                    ] }))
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
        .with_public_url(Some("https://rahvo.example.com".to_owned()));
    let state = AppState::new(pool).with_open_banking(Some(open_banking));
    state.setup.set("K7QM-4TPA");
    (app(state), shared)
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
        let body = json!({ "bank": "Example Bank", "country": "pt" });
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
    assert_eq!(
        shared.lock().unwrap().calls[1..],
        [
            "POST /auth".to_owned(),
            r#"POST /sessions "invented-code""#.to_owned(),
            format!("GET balances {UID_WALLET}"),
        ]
    );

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
    let mut before = alex.accounts().await;

    let state = alex.start(&shared).await;
    let second = connected(&alex.back(&format!("code=c&state={state}")).await);
    let mut after = alex.accounts().await;
    assert_eq!(after.len(), 4);
    let id = |a: &Value| a["id"].as_str().unwrap().to_owned();
    before.sort_by_key(id);
    after.sort_by_key(id);
    for (before, after) in before.iter().zip(&after) {
        assert_eq!(before["id"], after["id"]);
        assert_eq!(after["connection_id"], second.as_str());
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_account_is_renamed_retyped_and_untracked(pool: PgPool) {
    let (app, shared) = server(pool).await;
    let (alex, rui) = two_users(&app).await;
    let state = alex.start(&shared).await;
    connected(&alex.back(&format!("code=c&state={state}")).await);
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
    // The bank's account already has its own history.
    sqlx::query(
        "INSERT INTO transactions (user_id, account_id, currency, source, provider_tx_id,
                                   booked_on, amount_minor)
         SELECT user_id, id, currency, 'import', 'invented-1', '2026-12-02', -100
         FROM accounts WHERE id = $1::uuid",
    )
    .bind(&savings)
    .execute(&pool)
    .await
    .unwrap();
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

    // The bank account comes back to it on the next connection.
    let state = alex.start(&shared).await;
    connected(&alex.back(&format!("code=c&state={state}")).await);
    let accounts = alex.accounts().await;
    assert!(
        accounts.iter().all(|a| a["name"] != "Daily"),
        "no second Daily"
    );
    assert!(accounts.iter().any(|a| a["id"] == by_hand.as_str()));
}
