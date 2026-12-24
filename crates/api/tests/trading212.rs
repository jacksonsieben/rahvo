//! Investments with Trading 212 (spec 08), against Postgres (see `db.rs` for
//! `DATABASE_URL`) and a pretend Trading 212. The keys, accounts and amounts are
//! invented.

mod common;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, Days, Utc};
use common::{Answer, assert_error, call};
use rahvo_api::{
    AppState, app,
    trading212::{
        Trading212,
        sync::{Trigger, run, scheduled},
    },
    vault::{MasterKey, Vault},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const KEY: &str = "10000001INVENTEDKEY7Q2F";
const SECRET: &str = "an-invented-secret-value";
const TRANSACTIONS: &str = "history/transactions";
const DIVIDENDS: &str = "history/dividends";
const ORDERS: &str = "history/orders";

/// What the pretend Trading 212 has, and what it was asked.
struct Broker {
    /// `environment endpoint?query`, in order.
    calls: Vec<String>,
    /// The keys it accepts, with the number of their account.
    keys: HashMap<String, i64>,
    cash: f64,
    items: HashMap<&'static str, Vec<Value>>,
    /// Endpoints that answer an error instead, by what their call ends with.
    refuse: Vec<(&'static str, StatusCode)>,
    /// How many calls are still answered 429 first.
    limited: u32,
}

type Shared = Arc<Mutex<Broker>>;

fn ago(days: u64) -> DateTime<Utc> {
    Utc::now() - Days::new(days)
}

fn deposit(id: &str, days: u64, amount: f64) -> Value {
    json!({ "type": "DEPOSIT", "amount": amount, "currency": "EUR",
            "dateTime": ago(days), "reference": id })
}

fn buy(id: i64, days: u64, value: f64) -> Value {
    json!({
        "order": { "id": id + 500, "side": "BUY", "status": "FILLED", "ticker": "AAPL_US_EQ",
                   "createdAt": ago(days),
                   "instrument": { "ticker": "AAPL_US_EQ", "isin": "US0378331005",
                                   "name": "Apple", "currency": "USD" } },
        "fill": { "id": id, "type": "TRADE", "price": 229.35, "quantity": 3.5,
                  "filledAt": ago(days),
                  "walletImpact": { "currency": "EUR", "netValue": value, "fxRate": 1.0587,
                                    "realisedProfitLoss": 0,
                                    "taxes": [{ "name": "CURRENCY_CONVERSION_FEE",
                                                "quantity": -1.13, "currency": "EUR" }] } }
    })
}

impl Broker {
    /// Put in 1000, bought for 756.39, a dividend of 2.21, a fee of 0.50.
    fn new() -> Self {
        Self {
            calls: Vec::new(),
            keys: HashMap::from([(KEY.to_owned(), 7_000_001)]),
            cash: 245.32,
            items: HashMap::from([
                (
                    TRANSACTIONS,
                    vec![
                        json!({ "type": "FEE", "amount": 0.5, "currency": "EUR",
                                "dateTime": ago(5), "reference": "fee-1" }),
                        deposit("dep-1", 30, 1000.0),
                    ],
                ),
                (
                    DIVIDENDS,
                    vec![json!({
                        "type": "ORDINARY", "amount": 2.21, "currency": "EUR",
                        "paidOn": ago(8), "reference": "div-1", "ticker": "AAPL_US_EQ",
                        "instrument": { "ticker": "AAPL_US_EQ", "name": "Apple",
                                        "isin": "US0378331005", "currency": "USD" }
                    })],
                ),
                (
                    ORDERS,
                    vec![
                        json!({ "order": { "id": 9, "side": "BUY", "status": "CANCELLED",
                                           "ticker": "AAPL_US_EQ", "createdAt": ago(20) } }),
                        buy(1, 25, 756.39),
                    ],
                ),
            ]),
            refuse: Vec::new(),
            limited: 0,
        }
    }

    fn asked(&self, part: &str) -> usize {
        self.calls.iter().filter(|call| call.contains(part)).count()
    }
}

/// `GET /{environment}/api/v0/equity/{endpoint}`.
async fn answer(
    State(broker): State<Shared>,
    Path((environment, endpoint)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let mut broker = broker.lock().unwrap();
    let limit = query.get("limit").map_or("", String::as_str);
    broker
        .calls
        .push(format!("{environment} {endpoint}?limit={limit}"));
    if broker.limited > 0 {
        broker.limited -= 1;
        let reset = Utc::now().timestamp().to_string();
        return (
            StatusCode::TOO_MANY_REQUESTS,
            [("x-ratelimit-reset", reset)],
        )
            .into_response();
    }
    let account = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok()?.strip_prefix("Basic "))
        .and_then(|pair| String::from_utf8(STANDARD.decode(pair).ok()?).ok())
        .and_then(|pair| {
            let (key, secret) = pair.split_once(':')?;
            (secret == SECRET).then(|| broker.keys.get(key).copied())?
        });
    let Some(account) = account else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let call = broker.calls.last().unwrap();
    if let Some((_, status)) = broker.refuse.iter().find(|(end, _)| call.ends_with(end)) {
        return status.into_response();
    }
    let body = match endpoint.as_str() {
        "account/summary" => json!({
            "id": account, "currency": "EUR", "totalValue": broker.cash + 800.0,
            "cash": { "availableToTrade": broker.cash - 10.0, "inPies": 10.0,
                      "reservedForOrders": 0 },
            "investments": { "currentValue": 800.0, "totalCost": 755.26,
                             "realizedProfitLoss": 0, "unrealizedProfitLoss": 44.74 },
        }),
        "positions" => json!([{
            "instrument": { "ticker": "AAPL_US_EQ", "isin": "US0378331005", "name": "Apple",
                            "currency": "USD" },
            "quantity": 3.5, "currentPrice": 242.1, "averagePricePaid": 229.35,
            "createdAt": ago(25),
            "walletImpact": { "currency": "EUR", "currentValue": 800.0, "totalCost": 755.26,
                              "fxImpact": null, "unrealizedProfitLoss": 44.74 },
        }]),
        "metadata/instruments" => json!([]),
        history => {
            let Some(items) = broker.items.get(history) else {
                return StatusCode::NOT_FOUND.into_response();
            };
            let limit: usize = limit.parse().unwrap_or(20);
            let from: usize = query.get("cursor").map_or(0, |at| at.parse().unwrap());
            let page: Vec<_> = items.iter().skip(from).take(limit).collect();
            let next = (from + limit < items.len()).then(|| {
                format!(
                    "/api/v0/equity/{history}?limit={limit}&cursor={}",
                    from + limit
                )
            });
            json!({ "items": page, "nextPagePath": next })
        }
    };
    Json(body).into_response()
}

/// A server with Trading 212 on, somebody signed in, and the pretend broker.
struct World {
    pool: PgPool,
    app: Router,
    cookie: String,
    service: Arc<Trading212>,
    broker: Shared,
}

async fn world(pool: PgPool) -> World {
    let broker: Shared = Arc::new(Mutex::new(Broker::new()));
    let routes = Router::new()
        .route("/{environment}/api/v0/equity/{*endpoint}", get(answer))
        .with_state(broker.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });

    let vault = Vault::new(MasterKey::parse(&STANDARD.encode([7; 32])).unwrap());
    vault
        .prepare(&mut pool.acquire().await.unwrap())
        .await
        .unwrap();
    let service = Trading212::new(vault)
        .with_url(Some(url))
        .with_retry_delays(vec![Duration::ZERO; 2]);
    let state = AppState::new(pool.clone()).with_trading212(Some(service));
    state.setup.set("K7QM-4TPA");
    let service = state.trading212.clone().unwrap();
    let app = app(state);
    let account = json!({ "code": "K7QM-4TPA", "name": "Alex Doe", "email": "alex@example.com",
                          "password": "a long passphrase" });
    let answer = call(&app, Method::POST, "/api/setup", None, Some(account)).await;
    World {
        pool,
        cookie: answer.session_cookie(),
        app,
        service,
        broker,
    }
}

fn form() -> Value {
    json!({ "key": KEY, "secret": SECRET, "environment": "live", "name": "Trading 212 Invest" })
}

fn with(mut body: Value, name: &str, value: Value) -> Value {
    body[name] = value;
    body
}

impl World {
    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> Answer {
        call(&self.app, method, path, Some(&self.cookie), body).await
    }

    async fn get(&self, path: &str) -> Value {
        let answer = self.call(Method::GET, path, None).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        answer.body
    }

    async fn post(&self, body: Value) -> Answer {
        self.call(Method::POST, "/api/trading212/connections", Some(body))
            .await
    }

    /// Connects the account and waits for its first sync.
    async fn connect(&self) -> Uuid {
        let answer = self.post(form()).await;
        assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
        self.service.settled().await;
        answer.body["id"].as_str().unwrap().parse().unwrap()
    }

    async fn sync(&self, id: Uuid, trigger: Trigger) {
        let user = self.one("SELECT id FROM users").await;
        run(&self.pool, &self.service, user, id, trigger)
            .await
            .unwrap_or_else(|error| panic!("{}", error.code()));
    }

    async fn one<T>(&self, sql: &str) -> T
    where
        T: Send + Unpin + sqlx::Type<sqlx::Postgres>,
        T: for<'r> sqlx::Decode<'r, sqlx::Postgres>,
    {
        sqlx::query_scalar(sql).fetch_one(&self.pool).await.unwrap()
    }

    async fn count(&self, table: &str) -> i64 {
        self.one(&format!("SELECT count(*) FROM {table}")).await
    }

    async fn execute(&self, sql: &str) {
        sqlx::query(sql).execute(&self.pool).await.unwrap();
    }

    fn change(&self, change: impl FnOnce(&mut Broker)) {
        change(&mut self.broker.lock().unwrap());
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_key_connects_an_account_and_brings_all_of_it(pool: PgPool) {
    let world = world(pool).await;
    let ends = (Utc::now() + Days::new(5)).date_naive();
    let answer = world.post(with(form(), "expires_on", json!(ends))).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    // The first sync goes on in the background, and says how far it is.
    let steps = &answer.body["trading212"]["first_sync"]["steps"];
    assert_eq!(steps.as_array().unwrap().len(), 4, "{}", answer.body);
    world.service.settled().await;

    let connections = world.get("/api/connections").await;
    let connection = &connections[0];
    assert_eq!(connection["provider"], "trading212");
    assert_eq!(connection["institution"], "Trading 212");
    assert_eq!(connection["country"], Value::Null);
    assert_eq!(connection["status"], "expiring", "5 days left");
    assert_eq!(connection["last_error"], Value::Null);
    assert!(connection["synced_at"].is_string());
    let details = &connection["trading212"];
    assert_eq!(details["key_end"], "7Q2F");
    assert_eq!(details["environment"], "live");
    assert_eq!(details["first_sync"], Value::Null, "it ended");

    let accounts = world.get("/api/accounts").await;
    let account = &accounts[0];
    assert_eq!(account["name"], "Trading 212 Invest");
    assert_eq!(account["kind"], "investment");
    assert_eq!(account["by_hand"], false);
    // What it is worth, not a sum of what moved.
    assert_eq!(account["balance_minor"], 104_532);
    assert_eq!(account["investment"]["cash_minor"], 24_532);
    assert_eq!(account["investment"]["invested_minor"], 80_000);
    assert_eq!(account["investment"]["holdings"], 1);
    assert_eq!(account["balance_off_minor"], Value::Null);
    assert_eq!(account["transactions"], 3);

    let transactions = world.get("/api/transactions").await;
    let mut found: Vec<_> = transactions
        .as_array()
        .unwrap()
        .iter()
        .map(|tx| {
            (
                tx["description"].as_str().unwrap(),
                tx["amount_minor"].as_i64().unwrap(),
            )
        })
        .collect();
    found.sort_unstable();
    assert_eq!(
        found,
        [
            ("Apple · dividend", 221),
            ("Deposit", 100_000),
            ("Fee", -50)
        ]
    );
    let fill: (String, i64, String, String) = sqlx::query_as(
        "SELECT side, net_value_minor, quantity::text, taxes -> 0 ->> 'name'
         FROM investment_fills",
    )
    .fetch_one(&world.pool)
    .await
    .unwrap();
    assert_eq!(
        fill,
        (
            "buy".to_owned(),
            -75_639,
            "3.5".to_owned(),
            "CURRENCY_CONVERSION_FEE".to_owned()
        )
    );
    // None of this is income, so there is no month to show yet.
    let month = world.get("/api/month").await;
    assert_eq!(month["month"], Value::Null, "{month}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_key_is_stored_sealed_and_never_given_back(pool: PgPool) {
    let world = world(pool).await;
    let answer = world.post(form()).await;
    world.service.settled().await;
    let mut seen = vec![answer.body.to_string()];
    for path in ["/api/connections", "/api/accounts"] {
        seen.push(world.get(path).await.to_string());
    }
    let id = answer.body["id"].as_str().unwrap();
    seen.push(
        world
            .get(&format!("/api/connections/{id}/runs"))
            .await
            .to_string(),
    );
    for table in ["connections", "accounts", "sync_runs", "balance_snapshots"] {
        seen.push(
            world
                .one(&format!("SELECT json_agg(t)::text FROM {table} t"))
                .await,
        );
    }
    let sealed: Vec<u8> = world
        .one("SELECT credentials_sealed FROM connections")
        .await;
    seen.push(String::from_utf8_lossy(&sealed).into_owned());
    for text in seen {
        assert!(!text.contains(KEY) && !text.contains(SECRET), "{text}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn nothing_is_stored_unless_the_whole_check_passes(pool: PgPool) {
    let world = world(pool).await;
    let wrong = world.post(with(form(), "secret", json!("another"))).await;
    assert_eq!(wrong.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_error(&wrong.body, "trading212_key_refused");
    let calls = world.broker.lock().unwrap().calls.len();
    assert_eq!(calls, 1, "a wrong key is asked about once");

    for (endpoint, code) in [
        ("account/summary?limit=", "trading212_scope_account"),
        ("positions?limit=", "trading212_scope_portfolio"),
        ("orders?limit=1", "trading212_scope_history_orders"),
        ("dividends?limit=1", "trading212_scope_history_dividends"),
        (
            "transactions?limit=1",
            "trading212_scope_history_transactions",
        ),
        ("instruments?limit=", "trading212_scope_metadata"),
    ] {
        world.change(|broker| broker.refuse = vec![(endpoint, StatusCode::FORBIDDEN)]);
        let answer = world.post(form()).await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_error(&answer.body, code);
    }
    world.change(|broker| {
        broker.refuse = vec![("positions?limit=", StatusCode::INTERNAL_SERVER_ERROR)];
    });
    let down = world.post(form()).await;
    assert_eq!(down.status, StatusCode::BAD_GATEWAY);
    assert_error(&down.body, "trading212_unavailable");

    world.change(|broker| broker.refuse.clear());
    let yesterday = (Utc::now() - Days::new(2)).date_naive();
    let past = world
        .post(with(form(), "expires_on", json!(yesterday)))
        .await;
    assert_error(&past.body, "key_date_passed");
    let unnamed = world.post(with(form(), "name", json!(" "))).await;
    assert_error(&unnamed.body, "name_missing");
    for table in ["connections", "accounts", "sync_runs"] {
        assert_eq!(world.count(table).await, 0, "{table}");
    }

    // The metadata is answered once in 50 seconds, and no sync needs it.
    world.change(|broker| {
        broker.refuse = vec![("instruments?limit=", StatusCode::TOO_MANY_REQUESTS)];
    });
    world.connect().await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_account_is_connected_once_and_comes_back_after_its_key_was_erased(pool: PgPool) {
    let world = world(pool).await;
    let id = world.connect().await;
    assert_error(
        &world.post(form()).await.body,
        "trading212_already_connected",
    );
    // The practice account is another one, numbered apart.
    let demo = world.post(with(form(), "environment", json!("demo"))).await;
    assert_eq!(demo.status, StatusCode::CREATED);
    world.service.settled().await;
    assert!(world.broker.lock().unwrap().asked("demo account/summary") > 0);
    assert_eq!(world.count("accounts").await, 2);

    // What is for a bank's access does nothing to a key.
    let bank = format!("/api/connections/{id}");
    for (method, path) in [
        (Method::POST, format!("{bank}/renew")),
        (Method::POST, format!("{bank}/snooze")),
        (Method::DELETE, bank.clone()),
        (Method::DELETE, format!("{bank}/data")),
    ] {
        let answer = world.call(method, &path, None).await;
        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{path}");
    }

    let path = format!("/api/trading212/connections/{id}");
    let gone = world.call(Method::DELETE, &path, None).await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT);
    // No money is on its way to its account any more, and its data stays.
    let removed: bool = world
        .one("SELECT removed_at IS NOT NULL FROM connections WHERE environment = 'live'")
        .await;
    assert!(removed);
    let data = format!("{bank}/data");
    let kept = world.call(Method::DELETE, &data, None).await;
    assert_eq!(kept.status, StatusCode::NOT_FOUND);
    let erased: bool = world
        .one("SELECT bool_or(credentials_sealed IS NULL) FROM connections WHERE environment = 'live'")
        .await;
    assert!(erased);
    assert_eq!(
        world
            .get("/api/connections")
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        world.get("/api/accounts").await.as_array().unwrap().len(),
        2
    );
    assert_eq!(
        world.count("transactions").await,
        6,
        "what it brought stays"
    );
    let again = world.call(Method::DELETE, &path, None).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
    let sync = world
        .call(Method::POST, &format!("/api/connections/{id}/sync"), None)
        .await;
    assert_eq!(sync.status, StatusCode::NOT_FOUND);

    world.connect().await;
    assert_eq!(world.count("accounts").await, 2, "the same account");
    assert_eq!(world.count("transactions").await, 6, "nothing twice");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_history_is_read_to_its_end_and_later_only_its_news(pool: PgPool) {
    let world = world(pool).await;
    // One a day, newest first: three pages of 50.
    world.change(|broker| {
        let items = (1..=120).map(|day| deposit(&format!("dep-{day}"), day, 1.0));
        broker.items.insert(TRANSACTIONS, items.collect());
        broker.items.insert(ORDERS, Vec::new());
    });
    let id = world.connect().await;
    assert_eq!(world.count("transactions").await, 121);
    let page = "transactions?limit=50";
    assert_eq!(world.broker.lock().unwrap().asked(page), 3);
    let start: chrono::NaiveDate = world.one("SELECT history_start FROM accounts").await;
    assert!(start < (Utc::now() - Days::new(118)).date_naive());

    world.change(|broker| {
        broker.calls.clear();
        let items = broker.items.get_mut(TRANSACTIONS).unwrap();
        items.insert(0, deposit("dep-new", 0, 5.0));
    });
    world.sync(id, Trigger::Scheduled).await;
    assert_eq!(world.count("transactions").await, 122);
    // The first page had news; the second is all known and goes back far enough.
    assert_eq!(world.broker.lock().unwrap().asked(page), 2);

    // A history whose end was never reached is read whole again.
    world.execute("DELETE FROM investment_histories").await;
    world.change(|broker| broker.calls.clear());
    world.sync(id, Trigger::Scheduled).await;
    assert_eq!(world.broker.lock().unwrap().asked(page), 3);
    assert_eq!(world.count("transactions").await, 122);
}

#[sqlx::test(migrations = "../../migrations")]
async fn one_history_that_fails_leaves_the_others_alone(pool: PgPool) {
    let world = world(pool).await;
    // The key loses a permission after the check.
    world.change(|broker| broker.refuse = vec![("dividends?limit=50", StatusCode::FORBIDDEN)]);
    let id = world.connect().await;
    assert_eq!(world.count("transactions").await, 2);
    assert_eq!(world.count("investment_fills").await, 1);
    let connections = world.get("/api/connections").await;
    assert_eq!(connections[0]["status"], "error");
    assert_eq!(connections[0]["last_error"], "scope_history_dividends");
    let read: Vec<String> =
        sqlx::query_scalar("SELECT history FROM investment_histories ORDER BY history")
            .fetch_all(&world.pool)
            .await
            .unwrap();
    assert_eq!(read, ["orders", "transactions"]);

    world.change(|broker| broker.refuse.clear());
    world.sync(id, Trigger::Scheduled).await;
    let connections = world.get("/api/connections").await;
    assert_eq!(connections[0]["status"], "active");
    assert_eq!(connections[0]["last_error"], Value::Null);
    assert_eq!(world.count("transactions").await, 3);

    // Trading 212 is down: tried three times, and it says so after a day.
    world.change(|broker| {
        broker.calls.clear();
        broker.refuse = vec![("orders?limit=50", StatusCode::BAD_GATEWAY)];
    });
    world.sync(id, Trigger::Scheduled).await;
    assert_eq!(world.broker.lock().unwrap().asked("orders"), 3);
    assert_eq!(world.get("/api/connections").await[0]["status"], "active");
    world
        .execute("UPDATE connections SET failing_since = now() - interval '25 hours'")
        .await;
    world.sync(id, Trigger::Scheduled).await;
    assert_eq!(world.get("/api/connections").await[0]["status"], "error");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_rate_limit_is_waited_out(pool: PgPool) {
    let world = world(pool).await;
    let id = world.connect().await;
    world.change(|broker| broker.limited = 2);
    world.sync(id, Trigger::Scheduled).await;
    let failed: i64 = world
        .one("SELECT count(*) FROM sync_runs WHERE error IS NOT NULL")
        .await;
    assert_eq!(failed, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_cannot_be_read_is_kept_as_it_came(pool: PgPool) {
    let world = world(pool).await;
    world.change(|broker| {
        let items = broker.items.get_mut(TRANSACTIONS).unwrap();
        items.insert(
            0,
            json!({ "type": "SOMETHING_NEW", "amount": 1, "currency": "EUR",
                                "dateTime": ago(1), "reference": "new-1" }),
        );
        items.insert(0, with(deposit("usd-1", 1, 9.0), "currency", json!("USD")));
    });
    let id = world.connect().await;
    assert_eq!(world.count("transactions").await, 3);
    let runs = world.get(&format!("/api/connections/{id}/runs")).await;
    assert_eq!(runs[0]["job"], "history");
    assert_eq!(runs[0]["trigger"], "first");
    assert_eq!(runs[0]["unread"], 2);
    assert_eq!(runs[0]["inserted"], 4);
    assert_eq!(runs[1]["job"], "value");
    let kept: String = world
        .one("SELECT unread -> 1 ->> 'type' FROM sync_runs WHERE job = 'history'")
        .await;
    assert_eq!(kept, "SOMETHING_NEW");
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_cash_is_checked_against_what_moved(pool: PgPool) {
    let world = world(pool).await;
    let id = world.connect().await;
    let off = async || world.get("/api/accounts").await[0]["balance_off_minor"].clone();
    // A deposit and a buy since: 245.32 + 100 - 50.
    let now = || Utc::now() - chrono::Duration::milliseconds(1);
    world.change(|broker| {
        let mut new = deposit("dep-2", 0, 100.0);
        new["dateTime"] = json!(now());
        broker.items.get_mut(TRANSACTIONS).unwrap().insert(0, new);
        let mut new = buy(2, 0, 50.0);
        new["fill"]["filledAt"] = json!(now());
        broker.items.get_mut(ORDERS).unwrap().insert(0, new);
        broker.cash = 295.32;
    });
    world.sync(id, Trigger::Scheduled).await;
    assert_eq!(off().await, Value::Null, "it adds up");

    // 3.10 went, and nothing says where.
    world.change(|broker| broker.cash = 292.22);
    world.sync(id, Trigger::Scheduled).await;
    assert_eq!(off().await, -310);
    world.sync(id, Trigger::Opened).await;
    assert_eq!(off().await, -310, "the values alone check nothing");

    // It comes late, dated before the last check that matched.
    world.change(|broker| {
        let fee = json!({ "type": "FEE", "amount": 3.1, "currency": "EUR",
                          "dateTime": ago(2), "reference": "fee-late" });
        broker.items.get_mut(TRANSACTIONS).unwrap().insert(0, fee);
    });
    world.sync(id, Trigger::Scheduled).await;
    assert_eq!(off().await, Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_refused_key_stops_the_syncs_until_there_is_a_new_one(pool: PgPool) {
    let world = world(pool).await;
    let id = world.connect().await;
    world.change(|broker| broker.keys.clear());
    world.sync(id, Trigger::Scheduled).await;
    let connections = world.get("/api/connections").await;
    assert_eq!(connections[0]["status"], "revoked");
    assert_eq!(connections[0]["last_error"], "key_refused");
    assert_eq!(
        connections[0]["warning"], false,
        "nothing to renew at a bank"
    );
    assert_eq!(connections[0]["stopped_at"], Value::Null);
    assert_eq!(world.count("transactions").await, 3);
    world
        .execute("UPDATE connections SET scheduled_at = NULL")
        .await;
    assert_eq!(scheduled(&world.pool, &world.service).await.unwrap(), 0);
    let sync = world
        .call(Method::POST, &format!("/api/connections/{id}/sync"), None)
        .await;
    assert_error(&sync.body, "trading212_key_needed");

    let path = format!("/api/trading212/connections/{id}/key");
    let key = json!({ "key": "20000002INVENTEDKEYX9K1", "secret": SECRET });
    let put = async || world.call(Method::PUT, &path, Some(key.clone())).await;
    assert_error(&put().await.body, "trading212_key_refused");
    world.change(|broker| {
        broker
            .keys
            .insert("20000002INVENTEDKEYX9K1".to_owned(), 7_000_002);
    });
    assert_error(&put().await.body, "trading212_other_account");
    let still: String = world.one("SELECT key_end FROM connections").await;
    assert_eq!(still, "7Q2F", "a refused key changes nothing");

    world.change(|broker| {
        broker
            .keys
            .insert("20000002INVENTEDKEYX9K1".to_owned(), 7_000_001);
    });
    let replaced = put().await;
    assert_eq!(replaced.status, StatusCode::OK, "{}", replaced.body);
    world.service.settled().await;
    let connections = world.get("/api/connections").await;
    assert_eq!(connections[0]["status"], "active");
    assert_eq!(connections[0]["last_error"], Value::Null);
    assert_eq!(connections[0]["trading212"]["key_end"], "X9K1");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_key_past_its_date_is_not_used(pool: PgPool) {
    let world = world(pool).await;
    let id = world.connect().await;
    world
        .execute(
            "UPDATE connections SET scheduled_at = NULL, value_asked_at = NULL,
                                    consent_expires_at = now() - interval '1 minute'",
        )
        .await;
    world.change(|broker| broker.calls.clear());
    assert_eq!(world.get("/api/connections").await[0]["status"], "expired");
    assert_eq!(scheduled(&world.pool, &world.service).await.unwrap(), 0);
    let values = world
        .call(Method::POST, "/api/trading212/values", None)
        .await;
    assert_eq!(values.body, json!({ "refreshed": 0 }));
    let sync = world
        .call(Method::POST, &format!("/api/connections/{id}/sync"), None)
        .await;
    assert_error(&sync.body, "trading212_key_needed");
    assert!(world.broker.lock().unwrap().calls.is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn opening_the_app_reads_the_values_once_a_minute(pool: PgPool) {
    let world = world(pool).await;
    world.connect().await;
    let refresh = async || {
        world
            .call(Method::POST, "/api/trading212/values", None)
            .await
            .body["refreshed"]
            .clone()
    };
    assert_eq!(refresh().await, 0, "the first sync just read them");
    world
        .execute("UPDATE connections SET value_asked_at = now() - interval '61 seconds'")
        .await;
    world.change(|broker| {
        broker.calls.clear();
        broker.cash = 300.0;
    });
    assert_eq!(refresh().await, 1);
    assert_eq!(refresh().await, 0);
    let calls = world.broker.lock().unwrap().calls.clone();
    assert_eq!(
        calls,
        ["live account/summary?limit=", "live positions?limit="]
    );
    let accounts = world.get("/api/accounts").await;
    assert_eq!(accounts[0]["investment"]["cash_minor"], 30_000);
    assert_eq!(accounts[0]["balance_minor"], 110_000);
}

#[sqlx::test(migrations = "../../migrations")]
async fn it_syncs_by_itself_and_on_demand(pool: PgPool) {
    let world = world(pool).await;
    let id = world.connect().await;
    assert_eq!(scheduled(&world.pool, &world.service).await.unwrap(), 0);
    world
        .execute("UPDATE connections SET scheduled_at = now() - interval '7 hours'")
        .await;
    assert_eq!(scheduled(&world.pool, &world.service).await.unwrap(), 1);
    assert_eq!(scheduled(&world.pool, &world.service).await.unwrap(), 0);

    let path = format!("/api/connections/{id}/sync");
    let runs = world.call(Method::POST, &path, None).await;
    assert_eq!(runs.status, StatusCode::OK, "{}", runs.body);
    assert_eq!(runs.body[0]["trigger"], "on_demand");
    assert_eq!(runs.body[0]["known"], 4);
    let again = world.call(Method::POST, &path, None).await;
    assert_eq!(again.status, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrations = "../../migrations")]
async fn after_90_days_the_last_value_of_each_day_is_kept(pool: PgPool) {
    let world = world(pool).await;
    let id = world.connect().await;
    // Three readings on one day long ago, and three on one within the 90 days.
    for (days, hour) in [(100, 8), (100, 14), (100, 20), (50, 8), (50, 14), (50, 20)] {
        let day = (Utc::now() - Days::new(days)).date_naive();
        let at = day.and_hms_opt(hour, 0, 0).unwrap().and_utc();
        sqlx::query(
            "INSERT INTO balance_snapshots (user_id, account_id, source, amount_minor, currency,
                                            reference_date, created_at, balance_type, anchor)
             SELECT user_id, id, 'import', 1, 'EUR', $1, $2, part, part = 'total'
             FROM accounts, unnest(ARRAY['cash', 'investments', 'total']) AS part",
        )
        .bind(day)
        .bind(at)
        .execute(&world.pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO position_snapshots (user_id, account_id, ticker, name, quantity, price,
                                             instrument_currency, value_minor, cost_minor,
                                             currency, fetched_at)
             SELECT user_id, id, 'AAPL_US_EQ', 'Apple', 1, 1, 'USD', 1, 1, 'EUR', $1
             FROM accounts",
        )
        .bind(at)
        .execute(&world.pool)
        .await
        .unwrap();
    }
    let old = "SELECT count(*) FROM balance_snapshots WHERE amount_minor = 1";
    world.sync(id, Trigger::Opened).await;
    assert_eq!(
        world.one::<i64>(old).await,
        18,
        "only a whole sync tidies up"
    );
    world.sync(id, Trigger::Scheduled).await;
    assert_eq!(world.one::<i64>(old).await, 12);
    let held = "SELECT count(*) FROM position_snapshots WHERE value_minor = 1";
    assert_eq!(world.one::<i64>(held).await, 4);
    let last: f64 = world
        .one(
            "SELECT extract(hour FROM min(fetched_at) AT TIME ZONE 'UTC')::float8
             FROM position_snapshots",
        )
        .await;
    assert_eq!(last, 20.0, "the last of the day");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_deposit_is_a_transfer_from_the_bank_and_not_income(pool: PgPool) {
    let world = world(pool).await;
    let account = json!({ "name": "Daily", "kind": "checking", "currency": "EUR",
                          "balance_minor": 200_000 });
    let daily = world
        .call(Method::POST, "/api/accounts", Some(account))
        .await;
    let today = Utc::now().date_naive();
    world.change(|broker| {
        let mut new = deposit("dep-today", 0, 100.0);
        new["dateTime"] = json!(Utc::now());
        broker.items.insert(TRANSACTIONS, vec![new]);
    });
    world.connect().await;
    let spent = json!({ "account_id": daily.body["id"], "booked_on": today,
                        "amount_minor": -10_000, "description": "TRADING 212" });
    let written = world
        .call(Method::POST, "/api/transactions", Some(spent))
        .await;
    assert!(written.status.is_success(), "{}", written.body);
    // Nothing that arrived at Trading 212 is one of the month's transactions.
    let month = world.get("/api/month").await.to_string();
    assert!(!month.contains("\"Deposit\""), "{month}");
    assert!(!month.contains("dividend"), "{month}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn it_takes_the_place_of_an_account_kept_by_hand(pool: PgPool) {
    let world = world(pool).await;
    let account = json!({ "name": "Shares", "kind": "investment", "currency": "EUR",
                          "balance_minor": 50_000 });
    let hand = world
        .call(Method::POST, "/api/accounts", Some(account))
        .await;
    let id = world.connect().await;
    let synced: Uuid = world.one("SELECT id FROM accounts WHERE NOT by_hand").await;
    let merged = world
        .call(
            Method::POST,
            &format!("/api/accounts/{synced}/merge"),
            Some(json!({ "manual_account_id": hand.body["id"] })),
        )
        .await;
    assert_eq!(merged.status, StatusCode::OK, "{}", merged.body);
    assert_eq!(merged.body["name"], "Shares");
    assert_eq!(merged.body["investment"]["holdings"], 1);
    assert_eq!(merged.body["transactions"], 3);
    assert_eq!(world.count("investment_fills").await, 1);
    assert_eq!(world.count("investment_histories").await, 3);
    world.sync(id, Trigger::Scheduled).await;
    let accounts = world.get("/api/accounts").await;
    assert_eq!(accounts.as_array().unwrap().len(), 1);
    assert_eq!(accounts[0]["balance_minor"], 104_532);
    assert_eq!(accounts[0]["balance_off_minor"], Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_connection_is_only_its_owners(pool: PgPool) {
    let world = world(pool).await;
    let id = world.connect().await;
    world
        .execute(
            "INSERT INTO users (id, name, email)
             VALUES ('00000000-0000-4000-8000-0000000000ff', 'Sam', 'sam@example.com')",
        )
        .await;
    // Sam, who has nothing here, uses the session from now on.
    let mine: Uuid = world
        .one("SELECT id FROM users WHERE email = 'alex@example.com'")
        .await;
    let sam: Uuid = "00000000-0000-4000-8000-0000000000ff".parse().unwrap();
    let refused = run(&world.pool, &world.service, sam, id, Trigger::OnDemand).await;
    assert_eq!(refused.unwrap_err().code(), "trading212_key_needed");
    sqlx::query("UPDATE sessions SET user_id = $1 WHERE user_id = $2")
        .bind(sam)
        .bind(mine)
        .execute(&world.pool)
        .await
        .unwrap();
    assert_eq!(world.get("/api/connections").await, json!([]));
    assert_eq!(world.get("/api/accounts").await, json!([]));
    let path = format!("/api/trading212/connections/{id}");
    let answer = world.call(Method::DELETE, &path, None).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    let key = json!({ "key": KEY, "secret": SECRET });
    let answer = world
        .call(Method::PUT, &format!("{path}/key"), Some(key))
        .await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    let answer = world
        .call(Method::POST, "/api/trading212/values", None)
        .await;
    assert_eq!(answer.body, json!({ "refreshed": 0 }));
}

#[sqlx::test(migrations = "../../migrations")]
async fn without_a_master_key_it_is_off_and_everything_else_works(pool: PgPool) {
    let state = AppState::new(pool);
    state.setup.set("K7QM-4TPA");
    let app = app(state);
    let account = json!({ "code": "K7QM-4TPA", "name": "Alex Doe", "email": "alex@example.com",
                          "password": "a long passphrase" });
    let answer = call(&app, Method::POST, "/api/setup", None, Some(account)).await;
    let cookie = answer.session_cookie();
    let post = async |path, body| call(&app, Method::POST, path, Some(&cookie), body).await;
    let answer = post("/api/trading212/connections", Some(form())).await;
    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_error(&answer.body, "trading212_off");
    let answer = post("/api/trading212/values", None).await;
    assert_eq!(answer.body, json!({ "refreshed": 0 }));
}

/* ------------------------------------------------ the account's screens */

const DAY: &str = "%Y-%m-%d";

fn withdrawal(id: &str, days: u64, amount: f64) -> Value {
    json!({ "type": "WITHDRAW", "amount": amount, "currency": "EUR",
            "dateTime": ago(days), "reference": id })
}

impl World {
    async fn by_hand(&self, name: &str, kind: &str) -> String {
        let account = json!({ "name": name, "kind": kind, "currency": "EUR",
                              "balance_minor": 200_000 });
        let made = self
            .call(Method::POST, "/api/accounts", Some(account))
            .await;
        made.body["id"].as_str().unwrap().to_owned()
    }

    async fn write(&self, account: &str, days: u64, amount_minor: i64) -> String {
        let body = json!({ "account_id": account, "amount_minor": amount_minor,
                           "booked_on": ago(days).format(DAY).to_string(),
                           "description": "Bank" });
        let made = self
            .call(Method::POST, "/api/transactions", Some(body))
            .await;
        assert!(made.status.is_success(), "{}", made.body);
        made.body["id"].as_str().unwrap().to_owned()
    }

    /// Says that two transactions are one transfer.
    async fn pair(&self, debit: &str, credit: &str) {
        let answer = json!({ "answer": "pair", "rule": null, "pairs": [
            { "debit_transaction_id": debit, "credit_transaction_id": credit }] });
        let said = self
            .call(Method::POST, "/api/review/answers", Some(answer))
            .await;
        assert!(said.status.is_success(), "{} {}", said.status, said.body);
    }

    async fn moved(&self, reference: &str) -> String {
        let id: Uuid = self
            .one(&format!(
                "SELECT id FROM transactions WHERE provider_tx_id = 'tx:{reference}'"
            ))
            .await;
        id.to_string()
    }

    async fn account(&self) -> String {
        let id: Uuid = self.one("SELECT id FROM accounts WHERE NOT by_hand").await;
        id.to_string()
    }

    async fn month(&self) -> Value {
        self.get("/api/month").await["month"].clone()
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_account_shows_what_it_holds_and_what_was_put_in(pool: PgPool) {
    let world = world(pool).await;
    world.connect().await;
    let path = format!("/api/investments/{}", world.account().await);
    let shown = world.get(&path).await;
    assert_eq!(shown["currency"], "EUR");
    assert_eq!(shown["worth"]["total_minor"], 104_532);
    assert_eq!(shown["worth"]["cash_minor"], 24_532);
    assert_eq!(shown["worth"]["invested_minor"], 80_000);
    assert_eq!(shown["worth"]["cost_minor"], 75_526);
    assert_eq!(shown["put_in_minor"], 100_000);
    assert_eq!(shown["taken_out_minor"], 0);
    assert_eq!(shown["cash_check"]["off_minor"], 0);
    assert_eq!(shown["cash_check"]["since"], json!([]));

    let holdings = shown["holdings"].as_array().unwrap();
    assert_eq!(holdings.len(), 1);
    let apple = &holdings[0];
    assert_eq!(apple["ticker"], "AAPL_US_EQ");
    assert_eq!(apple["symbol"], "AAPL");
    assert_eq!(apple["quantity"], "3.5");
    assert_eq!(apple["price"], "242.1");
    assert_eq!(apple["price_currency"], "USD");
    assert_eq!(apple["value_minor"], 80_000);
    assert_eq!(apple["held_since"], ago(25).format(DAY).to_string());

    // Nothing was read before today; the deposit is 30 days old.
    let weeks = shown["over_time"].as_array().unwrap();
    assert_eq!(weeks.len(), 5);
    assert_eq!(weeks[0]["worth_minor"], Value::Null);
    assert_eq!(weeks[0]["put_in_minor"], 100_000);
    assert_eq!(weeks[4]["worth_minor"], 104_532);

    // The movements of the last month that has one: the fee is the newest.
    let newest = &shown["movements"][0];
    assert_eq!(newest["kind"], "fee");
    assert_eq!(newest["amount_minor"], -50);
    assert_eq!(newest["counts"], "inside");

    let history = world.get(&format!("{path}/holdings/AAPL_US_EQ")).await;
    let fill = &history["fills"][0];
    assert_eq!(fill["side"], "buy");
    assert_eq!(fill["amount_minor"], -75_639);
    assert_eq!(fill["fx_fee_minor"], 113);
    assert_eq!(fill["other_fees_minor"], 0);
    assert_eq!(fill["corporate"], false);
    assert_eq!(history["dividends"][0]["amount_minor"], 221);
    let none = world.get(&format!("{path}/holdings/NOTHING")).await;
    assert_eq!(none, json!({ "fills": [], "dividends": [] }));

    let year = ago(8).format("%Y").to_string();
    let received = world.get(&format!("{path}/dividends?year={year}")).await;
    assert_eq!(received["total_minor"], 221);
    assert_eq!(received["interest_minor"], 0);
    assert_eq!(
        received["holdings"],
        json!([{ "name": "Apple", "symbol": "AAPL", "payments": 1, "amount_minor": 221 }])
    );
    let empty = world.get(&format!("{path}/dividends?year=2001")).await;
    assert_eq!(empty["total_minor"], 0);
    assert_eq!(empty["payments"], json!([]));
    let years = empty["years"].as_array().unwrap();
    assert!(
        years.contains(&json!(2001)) && years.len() == 2,
        "{years:?}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_cash_that_is_off_shows_what_was_added_up(pool: PgPool) {
    let world = world(pool).await;
    let id = world.connect().await;
    let path = format!("/api/investments/{}", world.account().await);
    world.change(|broker| {
        let mut new = deposit("dep-2", 0, 100.0);
        new["dateTime"] = json!(Utc::now());
        broker.items.get_mut(TRANSACTIONS).unwrap().insert(0, new);
        let mut new = buy(2, 0, 50.0);
        new["fill"]["filledAt"] = json!(Utc::now());
        broker.items.get_mut(ORDERS).unwrap().insert(0, new);
        broker.cash = 292.22;
    });
    world.sync(id, Trigger::Scheduled).await;
    let check = world.get(&path).await["cash_check"].clone();
    assert_eq!(check["reported_minor"], 29_222);
    assert_eq!(check["off_minor"], -310);
    assert_eq!(check["matched"]["cash_minor"], 24_532);
    let since: Vec<_> = check["since"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["kind"].as_str().unwrap(),
                c["amount_minor"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(since, [("deposit", 10_000), ("buy", -5_000)]);
    // It adds up on the screen as it did in the check.
    let expected = 24_532 + since.iter().map(|(_, minor)| minor).sum::<i64>();
    assert_eq!(29_222 - expected, -310);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_month_counts_deposits_and_withdrawals_by_where_they_go(pool: PgPool) {
    let world = world(pool).await;
    let daily = world.by_hand("Daily", "checking").await;
    let jar = world.by_hand("Jar", "savings").await;
    world.change(|broker| {
        broker.items.insert(
            TRANSACTIONS,
            vec![
                deposit("in", 0, 300.0),
                withdrawal("spent", 0, 250.0),
                withdrawal("kept", 0, 40.0),
            ],
        );
        let mut paid = broker.items[DIVIDENDS].clone();
        paid[0]["paidOn"] = json!(Utc::now());
        broker.items.insert(DIVIDENDS, paid);
    });
    world.connect().await;
    let account = world.account().await;
    let path = format!("/api/investments/{account}");
    let sent = world.write(&daily, 0, -30_000).await;
    let before = world.month().await;
    // Until somebody says so, it is spent; what is at Trading 212 counts nowhere.
    assert_eq!(before["cascade"]["unplanned_minor"], 30_000);
    assert_eq!(before["cascade"]["income_minor"], 0);
    let counts = async |reference: &str| {
        let id = world.moved(reference).await;
        let shown = world.get(&path).await;
        let found = shown["movements"].as_array().unwrap();
        found.iter().find(|m| m["id"] == id).unwrap()["counts"].clone()
    };
    assert_eq!(counts("in").await, "unmatched");

    world.pair(&sent, &world.moved("in").await).await;
    let month = world.month().await;
    assert_eq!(month["cascade"]["saving_minor"], 30_000);
    assert_eq!(month["cascade"]["unplanned_minor"], 0);
    assert_eq!(month["cascade"]["free_now_minor"], -30_000);
    let other = &month["other_saving"][0]["other_side"];
    assert_eq!(other["account"], "Trading 212 Invest");
    assert_eq!(other["kind"], "investment");
    assert_eq!(other["amount_minor"], 30_000);
    assert_eq!(counts("in").await, "saving");
    // The dividend is said, and counted nowhere.
    assert_eq!(
        month["left_invested"],
        json!([{ "account_id": account, "account": "Trading 212 Invest", "amount_minor": 221 }])
    );

    // To the checking account: taken from savings, once.
    let back = world.write(&daily, 0, 25_000).await;
    world.pair(&world.moved("spent").await, &back).await;
    let month = world.month().await;
    assert_eq!(month["cascade"]["saving_minor"], 5_000);
    assert_eq!(month["cascade"]["taken_from_savings_minor"], 25_000);
    assert_eq!(month["cascade"]["income_minor"], 0);
    assert_eq!(month["cascade"]["free_now_minor"], -5_000);
    let taken = month["taken_from_savings"].as_array().unwrap();
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0]["account"], "Trading 212 Invest");
    assert_eq!(taken[0]["amount_minor"], -25_000);
    assert_eq!(taken[0]["other_side"]["account"], "Daily");
    assert_eq!(counts("spent").await, "taken_from_savings");

    // To the jar: it is still saved.
    let kept = world.write(&jar, 0, 4_000).await;
    world.pair(&world.moved("kept").await, &kept).await;
    assert_eq!(world.month().await["cascade"], month["cascade"]);
    assert_eq!(counts("kept").await, "transfer");

    // Untracked: the money only moves between the person's own accounts.
    let untracked = Some(json!({ "tracked": false }));
    world
        .call(
            Method::PATCH,
            &format!("/api/accounts/{account}"),
            untracked,
        )
        .await;
    let month = world.month().await;
    assert_eq!(month["cascade"]["saving_minor"], 0);
    assert_eq!(month["cascade"]["unplanned_minor"], 0);
    assert_eq!(month["cascade"]["income_minor"], 0);
    assert_eq!(month["left_invested"], json!([]));
    assert_eq!(counts("in").await, "transfer");
    assert_eq!(counts("spent").await, "transfer");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_untracked_account_is_still_asked_about(pool: PgPool) {
    let world = world(pool).await;
    let daily = world.by_hand("Daily", "checking").await;
    world.change(|broker| {
        broker
            .items
            .insert(TRANSACTIONS, vec![deposit("in", 0, 300.0)]);
    });
    world.connect().await;
    let account = world.account().await;
    let untracked = Some(json!({ "tracked": false }));
    world
        .call(
            Method::PATCH,
            &format!("/api/accounts/{account}"),
            untracked,
        )
        .await;
    world.write(&daily, 0, -30_000).await;
    let asked = world.get("/api/review").await;
    assert_eq!(asked[0]["question"], "pair", "{asked}");
    assert_eq!(
        asked[0]["choices"][0]["credit"]["id"],
        world.moved("in").await
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_investment_account_is_only_its_owners(pool: PgPool) {
    let world = world(pool).await;
    world.connect().await;
    let account = world.account().await;
    // An account kept by hand has nothing to show there.
    let shares = world.by_hand("Shares", "investment").await;
    // Sam, who has nothing here, uses the session after the first one.
    let refused = async |path: String| {
        let answer = world.call(Method::GET, &path, None).await;
        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{path}");
        assert_error(&answer.body, "not_found");
    };
    refused(format!("/api/investments/{shares}")).await;
    world
        .execute(
            "INSERT INTO users (id, name, email)
             VALUES ('00000000-0000-4000-8000-0000000000ff', 'Sam', 'sam@example.com')",
        )
        .await;
    world
        .execute("UPDATE sessions SET user_id = '00000000-0000-4000-8000-0000000000ff'")
        .await;
    for rest in ["", "/holdings/AAPL_US_EQ", "/dividends"] {
        refused(format!("/api/investments/{account}{rest}")).await;
    }
}
