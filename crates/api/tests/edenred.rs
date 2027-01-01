//! Connecting and syncing an Edenred meal card (spec 10), against Postgres (see `db.rs` for
//! `DATABASE_URL`) and a pretend Edenred. Nothing here calls Edenred; the
//! e-mail, password, codes, PIN, tokens and cards are invented.

mod common;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Json, Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, TimeDelta, Utc};
use common::{Answer, assert_error, call};
use rahvo_api::{
    AppState, app,
    edenred::{self, Edenred},
    vault::{EDENRED_PIN, EDENRED_REMEMBER_TOKEN, MasterKey, Vault},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const EMAIL: &str = "alex.doe@example.pt";
const PASSWORD: &str = "an invented password";
const CODE: &str = "482913";
const PIN: &str = "2468";
const QUERY: &str = "appVersion=4.2.9&appType=ANDROID&channel=MOBILE";
const STEP_TWO_TOKEN: &str = "invented-step-two-token";
const REMEMBER: &str = "invented-remember-me-token";
const PIN_TOKEN: &str = "invented-pin-token";
const MEAL_CARD_ID: &str = "invented-card-1001";
/// When the syncs run, unless a test says otherwise: noon in Lisbon.
const NOON: &str = "2026-12-09T12:00:00Z";

/// One call the pretend Edenred got.
#[derive(Debug, Clone)]
struct Seen {
    path: String,
    query: String,
    authorization: Option<String>,
    cookie: Option<String>,
    body: Value,
}

/// The pretend Edenred: what it was asked, and how it answers.
struct Fake {
    seen: Vec<Seen>,
    /// Cookie sessions it gave, and the `challengeId` of each.
    sessions: HashMap<String, String>,
    given: u32,
    /// An answer in place of the usual one, by path.
    instead: HashMap<&'static str, (StatusCode, Option<String>, Value)>,
    cards: Value,
    /// Every card's, the newest first.
    movements: Vec<Value>,
    /// Signing in with the PIN asks for a code again.
    pin_challenge: bool,
}

type Shared = Arc<Mutex<Fake>>;

const MOVEMENTS: &str = "/protected/card/invented-card-1001/accountmovement";
const SIGN_IN: &str = "/authenticate/default";
const CHALLENGE: &str = "/authenticate/default/challenge";
const REMEMBER_PIN: &str = "/protected/pin";
const PIN_SIGN_IN: &str = "/authenticate/pin";
const CARDS: &str = "/protected/card/list";
const BASE: &str = "/edenred-customer/v2";

fn cards() -> Value {
    json!([
        { "id": MEAL_CARD_ID, "number": "5xxx xxxx xxxx 4821", "status": "ACTIVE",
          "product": { "name": "Edenred Refeição", "productType": "RESTAURANT" } },
        { "id": 2002, "number": "5xxx xxxx xxxx 7310", "status": "ACTIVE",
          "product": { "name": "Edenred Educação", "productType": "EDUCATION" } },
    ])
}

fn data(value: Value) -> Response {
    Json(json!({ "data": value })).into_response()
}

fn refuse(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "message": message }))).into_response()
}

async fn answer(
    State(fake): State<Shared>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let text = |name: header::HeaderName| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    };
    let path = uri.path().strip_prefix(BASE).unwrap_or("").to_owned();
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let mut fake = fake.lock().unwrap();
    fake.seen.push(Seen {
        path: path.clone(),
        query: uri.query().unwrap_or("").to_owned(),
        authorization: text(header::AUTHORIZATION),
        cookie: text(header::COOKIE),
        body: body.clone(),
    });
    if uri.query() != Some(QUERY) {
        return refuse(StatusCode::BAD_REQUEST, "Unsupported app version");
    }
    if let Some((status, location, value)) = fake.instead.get(path.as_str()).cloned() {
        let mut response = (status, Json(value)).into_response();
        if let Some(location) = location {
            response
                .headers_mut()
                .insert(header::LOCATION, location.parse().unwrap());
        }
        return response;
    }
    let authorization = text(header::AUTHORIZATION);
    match (method, path.as_str()) {
        (Method::POST, SIGN_IN) => {
            if body["userId"] != EMAIL || body["password"] != PASSWORD {
                return refuse(StatusCode::UNAUTHORIZED, "Invalid credentials");
            }
            fake.given += 1;
            let session = format!("s{}", fake.given);
            let challenge = format!("challenge-{}", fake.given);
            fake.sessions.insert(session.clone(), challenge.clone());
            let mut response = data(json!({ "challengeId": challenge }));
            let headers = response.headers_mut();
            let cookie = format!("SESSION={session}; Path=/; Secure; HttpOnly");
            headers.append(header::SET_COOKIE, cookie.parse().unwrap());
            headers.append(header::SET_COOKIE, "lb=a; Path=/".parse().unwrap());
            response
        }
        (Method::POST, CHALLENGE) => {
            // Step 1's cookie session, or Edenred answers 409.
            let session = text(header::COOKIE).and_then(|line| {
                line.split("; ")
                    .find_map(|pair| pair.strip_prefix("SESSION=").map(str::to_owned))
            });
            let Some(challenge) = session.and_then(|s| fake.sessions.get(&s).cloned()) else {
                return refuse(StatusCode::CONFLICT, "Conflict");
            };
            if body["authenticationMfaProcessId"] != challenge.as_str()
                || body["userId"] != EMAIL
                || body["password"] != PASSWORD
                || body["rememberMe"] != true
            {
                return refuse(StatusCode::CONFLICT, "Conflict");
            }
            if body["token"] != CODE {
                return refuse(StatusCode::BAD_REQUEST, "Invalid code");
            }
            data(json!({ "token": STEP_TWO_TOKEN }))
        }
        (Method::POST, REMEMBER_PIN) => {
            if authorization.as_deref() != Some(STEP_TWO_TOKEN) {
                return refuse(StatusCode::UNAUTHORIZED, "Unauthorized");
            }
            if body["userId"] != EMAIL || body["password"] != PIN {
                return refuse(StatusCode::BAD_REQUEST, "Invalid PIN");
            }
            data(json!({ "value": REMEMBER }))
        }
        (Method::POST, PIN_SIGN_IN) => {
            if body["userId"] != REMEMBER || body["password"] != PIN {
                return refuse(StatusCode::UNAUTHORIZED, "Invalid PIN");
            }
            if fake.pin_challenge {
                return data(json!({ "challengeId": "challenge-again" }));
            }
            data(json!({ "token": PIN_TOKEN }))
        }
        (Method::GET, CARDS) => {
            if authorization.as_deref() != Some(PIN_TOKEN) {
                return refuse(StatusCode::UNAUTHORIZED, "Unauthorized");
            }
            data(fake.cards.clone())
        }
        (Method::GET, path) if path.ends_with("/accountmovement") => {
            if authorization.as_deref() != Some(PIN_TOKEN) {
                return refuse(StatusCode::UNAUTHORIZED, "Unauthorized");
            }
            let available = fake
                .movements
                .first()
                .map_or(json!(0), |newest| newest["balance"].clone());
            data(json!({
                "account": { "availableBalance": available },
                "movementList": fake.movements,
            }))
        }
        _ => refuse(StatusCode::NOT_FOUND, "Not found"),
    }
}

/// A movement as Edenred gives it. The amounts are written as it writes them.
fn movement(date: &str, name: &str, amount: &str, balance: &str) -> Value {
    let number = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    let purchase = amount.starts_with('-');
    json!({
        "transactionDate": date,
        "transactionType": if purchase { 4010 } else { 4040 },
        "transactionName": name,
        "amount": number(amount),
        "balance": number(balance),
        "mcc": if purchase { "5812" } else { "0" },
        "category": { "id": 1, "description": "Restauração" },
    })
}

const TOP_UP: &str = "Carregamento";
const LUNCH: &str = "Compra: CANTINA DO BAIRRO 9999-999 VILA EXEMPLO";

/// Three movements that follow one another, the newest first.
fn history() -> Vec<Value> {
    vec![
        movement("2026-12-03T12:48:31.207+0000", LUNCH, "-6.50", "181.05"),
        movement("2026-12-02T12:30:00.000+0000", LUNCH, "-9.80", "187.55"),
        movement("2026-12-01T08:00:00.000+0000", TOP_UP, "176.00", "197.35"),
    ]
}

/// A server with Edenred on, somebody signed in, and the pretend Edenred.
struct World {
    pool: PgPool,
    app: Router,
    cookie: String,
    vault: Vault,
    fake: Shared,
    service: Arc<Edenred>,
    /// What the syncs take for now.
    now: Arc<Mutex<DateTime<Utc>>>,
}

async fn world(pool: PgPool) -> World {
    world_with(pool, None).await
}

async fn world_with(pool: PgPool, life: Option<Duration>) -> World {
    let fake: Shared = Arc::new(Mutex::new(Fake {
        seen: Vec::new(),
        sessions: HashMap::new(),
        given: 0,
        instead: HashMap::new(),
        cards: cards(),
        movements: Vec::new(),
        pin_challenge: false,
    }));
    let routes = Router::new().fallback(answer).with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}{BASE}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });

    let vault = Vault::new(MasterKey::parse(&STANDARD.encode([7; 32])).unwrap());
    vault
        .prepare(&mut pool.acquire().await.unwrap())
        .await
        .unwrap();
    let now = Arc::new(Mutex::new(at(NOON)));
    let clock = now.clone();
    let mut service = Edenred::new(vault.clone())
        .with_url(Some(url))
        .with_retry_delays(vec![Duration::ZERO])
        .with_clock(move || *clock.lock().unwrap());
    if let Some(life) = life {
        service = service.with_setup_life(life);
    }
    let state = AppState::new(pool.clone()).with_edenred(Some(service));
    let service = state.edenred.clone().unwrap();
    state.setup.set("K7QM-4TPA");
    let app = app(state);
    let account = json!({ "code": "K7QM-4TPA", "name": "Alex Doe", "email": "alex@example.com",
                          "password": "a long passphrase" });
    let answer = call(&app, Method::POST, "/api/setup", None, Some(account)).await;
    World {
        pool,
        cookie: answer.session_cookie(),
        app,
        vault,
        fake,
        service,
        now,
    }
}

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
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

    async fn start(&self) -> Answer {
        let body = json!({ "email": EMAIL, "password": PASSWORD });
        self.call(Method::POST, "/api/edenred/setup", Some(body))
            .await
    }

    /// Step 1, which must pass: the setup's id.
    async fn started(&self) -> String {
        let answer = self.start().await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        answer.body["setup_id"].as_str().unwrap().to_owned()
    }

    async fn code(&self, setup: &str, code: &str) -> Answer {
        let path = format!("/api/edenred/setup/{setup}/code");
        self.call(Method::POST, &path, Some(json!({ "code": code })))
            .await
    }

    async fn pin(&self, setup: &str, pin: &str) -> Answer {
        let path = format!("/api/edenred/setup/{setup}/pin");
        self.call(Method::POST, &path, Some(json!({ "pin": pin })))
            .await
    }

    /// The three steps, which must pass: the answer of the last.
    async fn connect(&self) -> Value {
        let setup = self.started().await;
        let answer = self.code(&setup, CODE).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let answer = self.pin(&setup, PIN).await;
        assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
        // The first sync runs in the background.
        self.service.settled().await;
        answer.body
    }

    /// Connects a card that has [`history`].
    async fn connect_with_history(&self) -> Value {
        self.change(|fake| fake.movements = history());
        self.connect().await
    }

    /// What the syncs take for now from here on.
    fn set_now(&self, now: &str) {
        *self.now.lock().unwrap() = at(now);
    }

    fn later(&self, by: TimeDelta) {
        *self.now.lock().unwrap() += by;
    }

    /// Runs the connections that are due: how many they were.
    async fn scheduled(&self) -> usize {
        edenred::sync::scheduled(&self.pool, &self.service)
            .await
            .unwrap()
    }

    /// Makes every connection due, and syncs it.
    async fn sync(&self) {
        self.execute("UPDATE connections SET scheduled_at = NULL")
            .await;
        assert_eq!(self.scheduled().await, 1);
    }

    async fn execute(&self, sql: &str) {
        sqlx::query(sql).execute(&self.pool).await.unwrap();
    }

    async fn connection(&self) -> Value {
        self.get("/api/connections").await[0].clone()
    }

    async fn account(&self) -> Value {
        self.get("/api/accounts").await[0].clone()
    }

    /// The newest movement, on top of the ones before.
    fn moves(&self, movement: Value) {
        self.change(|fake| fake.movements.insert(0, movement));
    }

    /// How many calls went to `path`.
    fn calls(&self, path: &str) -> usize {
        self.seen().iter().filter(|seen| seen.path == path).count()
    }

    /// Edenred sends every sign-in with the PIN to its maintenance page.
    fn maintenance(&self) {
        self.change(|fake| {
            let to = Some("https://maintenance-page.example.pt/".to_owned());
            fake.instead
                .insert(PIN_SIGN_IN, (StatusCode::TEMPORARY_REDIRECT, to, json!({})));
        });
    }

    /// The three steps again, from the connection: the answer of the last.
    async fn sign_in_again(&self, connection_id: &str) -> Answer {
        let body = json!({ "email": EMAIL, "password": PASSWORD,
                           "connection_id": connection_id });
        let answer = self
            .call(Method::POST, "/api/edenred/setup", Some(body))
            .await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let setup = answer.body["setup_id"].as_str().unwrap().to_owned();
        let answer = self.code(&setup, CODE).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        self.pin(&setup, PIN).await
    }

    fn change(&self, change: impl FnOnce(&mut Fake)) {
        change(&mut self.fake.lock().unwrap());
    }

    fn instead(&self, path: &'static str, status: StatusCode, body: Value) {
        self.change(|fake| {
            fake.instead.insert(path, (status, None, body));
        });
    }

    fn seen(&self) -> Vec<Seen> {
        self.fake.lock().unwrap().seen.clone()
    }

    async fn count(&self, table: &str) -> i64 {
        sqlx::query_scalar(&format!("SELECT count(*) FROM {table}"))
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    /// Every row of a table, as text.
    async fn rows(&self, table: &str) -> String {
        let rows: Vec<String> =
            sqlx::query_scalar(&format!("SELECT row_to_json(t)::text FROM {table} t"))
                .fetch_all(&self.pool)
                .await
                .unwrap();
        rows.join("\n")
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn three_steps_connect_the_meal_card(pool: PgPool) {
    let world = world(pool).await;
    let status = world.get("/api/open-banking").await;
    assert_eq!(status["edenred"], true);

    let answer = world.start().await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(answer.body["sent_to"], "a•••@e•••.pt");
    assert!(answer.body["expires_at"].is_string());
    let setup = answer.body["setup_id"].as_str().unwrap().to_owned();

    // A code typed with a space is the code.
    let answer = world.code(&setup, "482 913").await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(answer.body["setup_id"], setup.as_str());

    let answer = world.pin(&setup, PIN).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    world.service.settled().await;
    let connected = answer.body;
    let accounts = connected["accounts"].as_array().unwrap();
    assert_eq!(accounts.len(), 1, "only the meal card: {connected}");
    assert_eq!(accounts[0]["name"], "Refeição •••• 4821");
    assert_eq!(accounts[0]["existing"], false);
    assert_eq!(
        connected["unsupported"],
        json!([{ "product": "Edenred Educação", "number_end": "7310" }])
    );

    // What Edenred was sent: the query on every call, step 1's cookies in
    // step 2, and each token as it is, without `Bearer`.
    let seen = world.seen();
    let paths: Vec<&str> = seen.iter().map(|seen| seen.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            SIGN_IN,
            CHALLENGE,
            REMEMBER_PIN,
            PIN_SIGN_IN,
            CARDS,
            // Its first sync, which signs in by itself.
            PIN_SIGN_IN,
            CARDS,
            MOVEMENTS,
        ]
    );
    assert!(seen.iter().all(|seen| seen.query == QUERY), "{seen:?}");
    assert_eq!(seen[0].cookie, None);
    assert_eq!(seen[0].body["rememberMe"], true);
    assert_eq!(seen[1].cookie.as_deref(), Some("SESSION=s1; lb=a"));
    assert_eq!(seen[1].body["token"], CODE);
    assert_eq!(seen[1].authorization, None);
    assert_eq!(seen[2].authorization.as_deref(), Some(STEP_TWO_TOKEN));
    assert_eq!(seen[4].authorization.as_deref(), Some(PIN_TOKEN));

    // The connection, and its account.
    let connections = world.get("/api/connections").await;
    let connection = &connections[0];
    assert_eq!(connection["id"], connected["connection_id"]);
    assert_eq!(connection["provider"], "edenred");
    assert_eq!(connection["institution"], "Edenred");
    assert_eq!(connection["country"], Value::Null);
    assert_eq!(connection["trading212"], Value::Null);
    assert_eq!(connection["edenred"]["email"], EMAIL);
    let listed = world.get("/api/accounts").await;
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["id"], accounts[0]["id"]);
    assert_eq!(listed[0]["kind"], "meal_card");
    assert_eq!(listed[0]["currency"], "EUR");
    assert_eq!(listed[0]["by_hand"], false);
    assert_eq!(listed[0]["connection_id"], connected["connection_id"]);

    // Kept: the e-mail as it is; the token, the PIN and the card's id sealed.
    // The password, the code and the short-lived tokens: nowhere.
    let id: Uuid = connected["connection_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let (email, remember, pin): (String, Vec<u8>, Vec<u8>) = sqlx::query_as(
        "SELECT email, remember_token_sealed, pin_sealed FROM edenred_connections WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&world.pool)
    .await
    .unwrap();
    assert_eq!(email, EMAIL);
    let mut db = world.pool.acquire().await.unwrap();
    let opened = world
        .vault
        .open(&mut db, EDENRED_REMEMBER_TOKEN.of(id), &remember)
        .await
        .unwrap();
    assert_eq!(opened, REMEMBER.as_bytes());
    let opened = world
        .vault
        .open(&mut db, EDENRED_PIN.of(id), &pin)
        .await
        .unwrap();
    assert_eq!(opened, PIN.as_bytes());
    assert_ne!(pin, PIN.as_bytes());
    // The code and the PIN are a few digits, which an id or a time could have
    // by chance: they aren't looked for.
    for table in ["edenred_connections", "connections", "accounts"] {
        let rows = world.rows(table).await;
        for secret in [
            PASSWORD,
            REMEMBER,
            STEP_TWO_TOKEN,
            PIN_TOKEN,
            MEAL_CARD_ID,
            "challenge-1",
        ] {
            assert!(!rows.contains(secret), "{table} has {secret}: {rows}");
        }
    }

    // The setup ended with the connection.
    let answer = world.pin(&setup, PIN).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    assert_error(&answer.body, "setup_not_found");
}

#[sqlx::test(migrations = "../../migrations")]
async fn each_step_says_what_was_wrong_and_can_be_tried_again(pool: PgPool) {
    let world = world(pool).await;
    let body = json!({ "email": EMAIL, "password": "not the password" });
    let answer = world
        .call(Method::POST, "/api/edenred/setup", Some(body))
        .await;
    assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_error(&answer.body, "edenred_credentials");
    for body in [
        json!({ "email": "not an e-mail", "password": PASSWORD }),
        json!({ "email": EMAIL, "password": "" }),
    ] {
        let answer = world
            .call(Method::POST, "/api/edenred/setup", Some(body))
            .await;
        assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_error(&answer.body, "edenred_credentials");
    }
    // Those two never reached Edenred.
    assert_eq!(world.seen().len(), 1);

    let setup = world.started().await;
    let answer = world.pin(&setup, PIN).await;
    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_error(&answer.body, "edenred_code_first");

    let answer = world.code(&setup, "000000").await;
    assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_error(&answer.body, "edenred_code");
    let answer = world.code(&setup, "   ").await;
    assert_error(&answer.body, "edenred_code");
    let answer = world.code(&setup, CODE).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);

    let answer = world.pin(&setup, "1111").await;
    assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_error(&answer.body, "edenred_pin");
    assert_eq!(world.count("connections").await, 0);
    let answer = world.pin(&setup, PIN).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_code_that_expired_asks_for_a_new_one(pool: PgPool) {
    let world = world(pool).await;
    let setup = world.started().await;
    world.instead(
        CHALLENGE,
        StatusCode::BAD_REQUEST,
        json!({ "message": "Token expired" }),
    );
    let answer = world.code(&setup, CODE).await;
    assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_error(&answer.body, "edenred_code_expired");
    world.change(|fake| fake.instead.clear());

    // A new code: step 1 again, in a new cookie session.
    let path = format!("/api/edenred/setup/{setup}/resend");
    let answer = world.call(Method::POST, &path, None).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(answer.body["setup_id"], setup.as_str());
    assert_eq!(answer.body["sent_to"], "a•••@e•••.pt");
    let answer = world.code(&setup, CODE).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let seen = world.seen();
    let last = seen.last().unwrap();
    assert_eq!(last.cookie.as_deref(), Some("SESSION=s2; lb=a"));
    assert_eq!(last.body["authenticationMfaProcessId"], "challenge-2");
}

#[sqlx::test(migrations = "../../migrations")]
async fn step_two_needs_step_ones_session_at_edenred(pool: PgPool) {
    let world = world(pool).await;
    let setup = world.started().await;
    // Edenred forgot the cookie session: 409, and the setup ends.
    world.change(|fake| fake.sessions.clear());
    let answer = world.code(&setup, CODE).await;
    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_error(&answer.body, "edenred_setup_lost");
    let answer = world.code(&setup, CODE).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    assert_error(&answer.body, "setup_not_found");

    // A 500 there says the same.
    let setup = world.started().await;
    world.instead(CHALLENGE, StatusCode::INTERNAL_SERVER_ERROR, json!({}));
    let answer = world.code(&setup, CODE).await;
    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_error(&answer.body, "edenred_setup_lost");
}

#[sqlx::test(migrations = "../../migrations")]
async fn edenred_down_blocked_or_changed(pool: PgPool) {
    let world = world(pool).await;
    world.instead(SIGN_IN, StatusCode::SERVICE_UNAVAILABLE, json!({}));
    let answer = world.start().await;
    assert_eq!(answer.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_error(&answer.body, "edenred_unavailable");

    world.change(|fake| {
        let to = Some("https://www.example.pt/maintenance".to_owned());
        fake.instead
            .insert(SIGN_IN, (StatusCode::FOUND, to, json!({})));
    });
    let answer = world.start().await;
    assert_eq!(answer.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_error(&answer.body, "edenred_unavailable");

    world.instead(
        SIGN_IN,
        StatusCode::FORBIDDEN,
        json!({ "message": "User blocked" }),
    );
    let answer = world.start().await;
    assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_error(&answer.body, "edenred_locked");
    world.instead(SIGN_IN, StatusCode::TOO_MANY_REQUESTS, json!({}));
    let answer = world.start().await;
    assert_error(&answer.body, "edenred_locked");

    world.instead(SIGN_IN, StatusCode::OK, json!({ "data": { "other": 1 } }));
    let answer = world.start().await;
    assert_eq!(answer.status, StatusCode::BAD_GATEWAY);
    assert_error(&answer.body, "edenred_changed");

    // Down at step 2: the setup stays, to try again in a moment.
    world.change(|fake| fake.instead.clear());
    let setup = world.started().await;
    world.instead(CHALLENGE, StatusCode::SERVICE_UNAVAILABLE, json!({}));
    let answer = world.code(&setup, CODE).await;
    assert_eq!(answer.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_error(&answer.body, "edenred_unavailable");
    world.change(|fake| fake.instead.clear());
    let answer = world.code(&setup, CODE).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);

    // Down at step 3: the same.
    world.instead(CARDS, StatusCode::BAD_GATEWAY, json!({}));
    let answer = world.pin(&setup, PIN).await;
    assert_eq!(answer.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_error(&answer.body, "edenred_unavailable");
    assert_eq!(world.count("connections").await, 0);
    world.change(|fake| fake.instead.clear());
    let answer = world.pin(&setup, PIN).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_login_without_a_meal_card_connects_nothing(pool: PgPool) {
    let world = world(pool).await;
    world.change(|fake| fake.cards = json!([cards()[1].clone()]));
    let setup = world.started().await;
    world.code(&setup, CODE).await;
    let answer = world.pin(&setup, PIN).await;
    assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_error(&answer.body, "edenred_no_card");
    assert_eq!(world.count("connections").await, 0);
    assert_eq!(world.count("accounts").await, 0);
    let answer = world.pin(&setup, PIN).await;
    assert_error(&answer.body, "setup_not_found");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_pin_that_asks_for_a_code_again_ends_the_setup(pool: PgPool) {
    let world = world(pool).await;
    world.change(|fake| fake.pin_challenge = true);
    let setup = world.started().await;
    world.code(&setup, CODE).await;
    let answer = world.pin(&setup, PIN).await;
    assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_error(&answer.body, "edenred_pin_challenge");
    assert_eq!(world.count("edenred_connections").await, 0);
    let answer = world.pin(&setup, PIN).await;
    assert_error(&answer.body, "setup_not_found");
}

#[sqlx::test(migrations = "../../migrations")]
async fn connecting_again_keeps_the_account(pool: PgPool) {
    let world = world(pool).await;
    let first = world.connect().await;
    let account = first["accounts"][0]["id"].clone();
    // As when the connection must sign in again.
    world
        .call(
            Method::PATCH,
            &format!("/api/accounts/{}", account.as_str().unwrap()),
            Some(json!({ "name": "Lunch card" })),
        )
        .await;
    let again = world.connect().await;
    assert_eq!(again["connection_id"], first["connection_id"]);
    assert_eq!(again["accounts"][0]["id"], account);
    assert_eq!(again["accounts"][0]["name"], "Lunch card");
    assert_eq!(again["accounts"][0]["existing"], true);
    assert_eq!(world.count("connections").await, 1);
    assert_eq!(world.count("edenred_connections").await, 1);
    assert_eq!(world.count("accounts").await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_setup_expires_and_the_connector_can_be_off(pool: PgPool) {
    let world = world_with(pool, Some(Duration::ZERO)).await;
    let setup = world.started().await;
    let answer = world.code(&setup, CODE).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    assert_error(&answer.body, "setup_not_found");
    assert_eq!(world.seen().len(), 1, "step 2 never reached Edenred");

    let world = World {
        app: app(AppState::new(world.pool.clone())),
        ..world
    };
    let answer = world.start().await;
    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_error(&answer.body, "edenred_off");
    let status = world.get("/api/open-banking").await;
    assert_eq!(status["edenred"], false);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_setup_ends_when_asked(pool: PgPool) {
    let world = world(pool).await;
    let setup = world.started().await;
    let path = format!("/api/edenred/setup/{setup}");
    let answer = world.call(Method::DELETE, &path, None).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);
    let answer = world.call(Method::DELETE, &path, None).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    let answer = world.code(&setup, CODE).await;
    assert_error(&answer.body, "setup_not_found");

    // A new step 1 replaces the setup before it.
    let first = world.started().await;
    let second = world.started().await;
    assert_ne!(first, second);
    let answer = world.code(&first, CODE).await;
    assert_error(&answer.body, "setup_not_found");
    let answer = world.code(&second, CODE).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_setup_and_its_connection_are_only_their_owners(pool: PgPool) {
    let world = world(pool).await;
    let connected = world.connect().await;
    let mine: Uuid = sqlx::query_scalar("SELECT id FROM users")
        .fetch_one(&world.pool)
        .await
        .unwrap();
    let sam: Uuid = "00000000-0000-4000-8000-0000000000ff".parse().unwrap();
    sqlx::query("INSERT INTO users (id, name, email) VALUES ($1, 'Sam', 'sam@example.com')")
        .bind(sam)
        .execute(&world.pool)
        .await
        .unwrap();
    // Sam, who has nothing here, uses the session from now on.
    let setup_of_mine = world.started().await;
    sqlx::query("UPDATE sessions SET user_id = $1 WHERE user_id = $2")
        .bind(sam)
        .bind(mine)
        .execute(&world.pool)
        .await
        .unwrap();
    let answer = world.code(&setup_of_mine, CODE).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    assert_error(&answer.body, "setup_not_found");
    let path = format!("/api/edenred/setup/{setup_of_mine}");
    let answer = world.call(Method::DELETE, &path, None).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    let path = format!("{path}/resend");
    let answer = world.call(Method::POST, &path, None).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    assert_eq!(world.get("/api/connections").await, json!([]));
    assert_eq!(world.get("/api/accounts").await, json!([]));

    // Sam's own login of the same card gets an account of Sam's.
    let theirs = world.connect().await;
    assert_ne!(theirs["connection_id"], connected["connection_id"]);
    assert_eq!(theirs["accounts"][0]["existing"], false);
    assert_eq!(world.count("edenred_connections").await, 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_meal_card_comes_only_from_its_connection(pool: PgPool) {
    let world = world(pool).await;
    let by_hand = json!({ "name": "Lunch", "kind": "meal_card", "currency": "EUR",
                          "balance_minor": 12_000 });
    let answer = world
        .call(Method::POST, "/api/accounts", Some(by_hand))
        .await;
    assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_error(&answer.body, "meal_card_by_hand");

    let checking = json!({ "name": "Daily", "kind": "checking", "currency": "EUR",
                           "balance_minor": 12_000 });
    let answer = world
        .call(Method::POST, "/api/accounts", Some(checking))
        .await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    let path = format!("/api/accounts/{}", answer.body["id"].as_str().unwrap());
    let answer = world
        .call(Method::PATCH, &path, Some(json!({ "kind": "meal_card" })))
        .await;
    assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_error(&answer.body, "meal_card_by_hand");

    let connected = world.connect().await;
    let card = connected["accounts"][0]["id"].as_str().unwrap();
    let path = format!("/api/accounts/{card}");
    let answer = world
        .call(Method::PATCH, &path, Some(json!({ "kind": "checking" })))
        .await;
    assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_error(&answer.body, "meal_card_by_hand");
    // Its own kind, sent again with a new name, is fine.
    let change = json!({ "name": "Lunch card", "kind": "meal_card" });
    let answer = world.call(Method::PATCH, &path, Some(change)).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(answer.body["kind"], "meal_card");
}

/* ----------------------------------------------------------------- sync */

#[sqlx::test(migrations = "../../migrations")]
async fn the_first_sync_brings_the_movements(pool: PgPool) {
    let world = world(pool).await;
    let connected = world.connect_with_history().await;
    let connection = world.connection().await;
    assert_eq!(connection["status"], "active");
    assert_eq!(at(connection["synced_at"].as_str().unwrap()), at(NOON));
    assert_eq!(connection["last_error"], Value::Null);
    assert!(connection["edenred"]["next_sync_at"].is_string());

    let account = world.account().await;
    assert_eq!(account["balance_minor"], 18_105);
    assert_eq!(account["history_start"], "2026-12-01");
    assert_eq!(account["transactions"], 3);
    assert_eq!(account["balance_off_minor"], Value::Null);
    assert_eq!(account["gaps"], json!([]));

    let all = world.get("/api/transactions").await;
    let find = |amount: i64| {
        all.as_array()
            .unwrap()
            .iter()
            .find(|tx| tx["amount_minor"] == amount)
            .unwrap_or_else(|| panic!("{amount} in {all}"))
    };
    let lunch = find(-980);
    assert_eq!(lunch["booked_on"], "2026-12-02");
    assert_eq!(lunch["description"], LUNCH);
    assert_eq!(lunch["counterparty_name"], "CANTINA DO BAIRRO");
    assert_eq!(lunch["flow"], "expense");
    assert_eq!(lunch["manual"], false);
    // The merchant code says what it is, and alone it only asks.
    assert_eq!(lunch["suggestion"]["category"], "eating_out");
    assert_eq!(
        lunch["meal_card"],
        json!({ "at": "2026-12-02T12:30:00Z", "balance_minor": 18_755, "mcc": "5812" })
    );
    let top_up = find(17_600);
    assert_eq!(top_up["meal_card"]["balance_minor"], 19_735);
    assert_eq!(top_up["meal_card"]["mcc"], Value::Null);
    assert_eq!(top_up["flow"], "income");
    assert_eq!(top_up["counterparty_name"], Value::Null);
    let rules: i64 =
        sqlx::query_scalar("SELECT count(*) FROM transaction_flows WHERE source = 'rule'")
            .fetch_one(&world.pool)
            .await
            .unwrap();
    assert_eq!(rules, 3);

    let path = format!(
        "/api/connections/{}/runs",
        connected["connection_id"].as_str().unwrap()
    );
    let runs = world.get(&path).await;
    assert_eq!(runs.as_array().unwrap().len(), 1);
    assert_eq!(runs[0]["trigger"], "first");
    assert_eq!(runs[0]["received"], 3);
    assert_eq!(runs[0]["inserted"], 3);
    assert_eq!(runs[0]["date_from"], "2026-12-01");
    assert_eq!(runs[0]["date_to"], "2026-12-03");
    assert_eq!(runs[0]["error"], Value::Null);

    // The card's id and what signs in are nowhere in the clear.
    for table in ["transactions", "sync_runs", "balance_snapshots"] {
        let rows = world.rows(table).await;
        for secret in [REMEMBER, PIN_TOKEN, MEAL_CARD_ID] {
            assert!(!rows.contains(secret), "{table} has {secret}: {rows}");
        }
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_movement_is_imported_once(pool: PgPool) {
    let world = world(pool).await;
    world.connect_with_history().await;
    world.sync().await;
    assert_eq!(world.count("transactions").await, 3);
    // Two lunches alike, but for the balance after.
    let when = "2026-12-04T12:48:31.207+0000";
    world.moves(movement(when, LUNCH, "-5.00", "176.05"));
    world.moves(movement(when, LUNCH, "-5.00", "171.05"));
    world.sync().await;
    assert_eq!(world.count("transactions").await, 5);
    let account = world.account().await;
    assert_eq!(account["balance_minor"], 17_105);
    assert_eq!(account["gaps"], json!([]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_the_person_says_of_a_movement_stays(pool: PgPool) {
    let world = world(pool).await;
    world.connect_with_history().await;
    world
        .execute(
            "UPDATE transaction_flows SET flow = 'ignored', source = 'user'
             WHERE transaction_id = (SELECT id FROM transactions WHERE amount_minor = -980)",
        )
        .await;
    world.sync().await;
    let all = world.get("/api/transactions").await;
    let lunch = all
        .as_array()
        .unwrap()
        .iter()
        .find(|tx| tx["amount_minor"] == -980)
        .unwrap();
    assert_eq!(lunch["flow"], "ignored");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_missing_movement_shows_until_it_comes(pool: PgPool) {
    let world = world(pool).await;
    let mut without = history();
    let left_out = without.remove(1);
    world.change(|fake| fake.movements = without);
    world.connect().await;
    let missing = json!([{ "from": "2026-12-01", "to": "2026-12-03",
                           "reason": "missing_movement", "unexplained_minor": -980 }]);
    assert_eq!(world.account().await["gaps"], missing);
    world.sync().await;
    assert_eq!(world.account().await["gaps"], missing, "said once");
    let breaks: Vec<Option<i32>> = sqlx::query_scalar("SELECT chain_breaks FROM sync_runs")
        .fetch_all(&world.pool)
        .await
        .unwrap();
    assert_eq!(breaks, [Some(1), Some(1)]);

    world.change(|fake| fake.movements.insert(1, left_out));
    world.sync().await;
    assert_eq!(world.account().await["gaps"], json!([]));
    assert_eq!(world.count("transactions").await, 3);
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_fell_out_between_two_syncs_is_a_gap(pool: PgPool) {
    let world = world(pool).await;
    world.connect_with_history().await;
    // Down for two months, and more than 60 movements since.
    world.set_now("2027-02-10T12:00:00Z");
    world.change(|fake| {
        fake.movements = vec![
            movement("2027-02-09T12:00:00.000+0000", LUNCH, "-10.00", "90.00"),
            movement("2027-02-08T12:00:00.000+0000", LUNCH, "-10.00", "100.00"),
        ];
    });
    world.sync().await;
    // 110.00 before the oldest of them, and 181.05 after the newest stored.
    let gap = json!([{ "from": "2026-12-03", "to": "2027-02-08", "reason": "not_synced",
                       "unexplained_minor": -7_105 }]);
    let account = world.account().await;
    assert_eq!(account["gaps"], gap);
    assert_eq!(account["balance_minor"], 9_000);
    assert_eq!(account["history_start"], "2026-12-01");
    // Nothing fills it later, and nothing says it twice.
    world.sync().await;
    assert_eq!(world.account().await["gaps"], gap);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_movement_that_cannot_be_read_is_kept_apart(pool: PgPool) {
    let world = world(pool).await;
    let mut odd = history();
    odd[0]["amount"] = json!("a lot");
    world.change(|fake| fake.movements = odd);
    let connected = world.connect().await;
    assert_eq!(world.count("transactions").await, 2);
    let path = format!(
        "/api/connections/{}/runs",
        connected["connection_id"].as_str().unwrap()
    );
    let runs = world.get(&path).await;
    assert_eq!(runs[0]["received"], 3);
    assert_eq!(runs[0]["unread"], 1);
    assert_eq!(world.connection().await["status"], "active");
}

#[sqlx::test(migrations = "../../migrations")]
async fn four_syncs_a_day_and_none_at_night(pool: PgPool) {
    let world = world(pool).await;
    world.connect_with_history().await;
    world
        .execute("UPDATE connections SET sync_offset = 0")
        .await;
    // The first sync, at noon, was this slot's.
    assert_eq!(world.scheduled().await, 0);
    let mut ran = Vec::new();
    world.set_now("2026-12-09T15:00:00Z");
    for _ in 0..24 * 4 {
        if world.scheduled().await == 1 {
            ran.push(world.now.lock().unwrap().to_rfc3339());
        }
        world.later(TimeDelta::minutes(15));
    }
    assert_eq!(
        ran,
        [
            "2026-12-09T16:00:00+00:00",
            "2026-12-09T20:30:00+00:00",
            "2026-12-10T07:00:00+00:00",
            "2026-12-10T11:30:00+00:00",
        ]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_failure_is_tried_again_and_shows_after_a_day(pool: PgPool) {
    let world = world(pool).await;
    world.connect_with_history().await;
    world.instead(PIN_SIGN_IN, StatusCode::BAD_GATEWAY, json!({}));
    let before = world.calls(PIN_SIGN_IN);
    world.sync().await;
    assert_eq!(world.calls(PIN_SIGN_IN), before + 2, "one try again");
    let connection = world.connection().await;
    assert_eq!(connection["status"], "active");
    assert_eq!(connection["last_error"], "network");
    let since = connection["edenred"]["failing_since"].as_str().unwrap();
    assert_eq!(at(since), at(NOON));

    // At night it is expected, and doesn't count: not even when asked for.
    world.set_now("2026-12-10T03:00:00Z");
    assert_eq!(world.scheduled().await, 0);

    world.set_now("2026-12-10T12:00:00Z");
    world.sync().await;
    let connection = world.connection().await;
    assert_eq!(connection["status"], "error");
    assert_eq!(world.count("transactions").await, 3, "nothing is lost");

    // It keeps trying, and one that works clears it.
    world.change(|fake| fake.instead.clear());
    world.sync().await;
    let connection = world.connection().await;
    assert_eq!(connection["status"], "active");
    assert_eq!(connection["last_error"], Value::Null);
    assert_eq!(connection["edenred"]["failing_since"], Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn maintenance_is_never_an_error(pool: PgPool) {
    let world = world(pool).await;
    world.connect_with_history().await;
    world.maintenance();
    let before = world.calls(PIN_SIGN_IN);
    world.sync().await;
    assert_eq!(world.calls(PIN_SIGN_IN), before + 1, "not tried again");
    // As long as the one that was seen, and longer.
    world.set_now("2026-12-11T12:00:00Z");
    world.sync().await;
    let connection = world.connection().await;
    assert_eq!(connection["status"], "active");
    assert_eq!(connection["last_error"], "maintenance");
    let since = connection["edenred"]["maintenance_since"].as_str().unwrap();
    assert_eq!(at(since), at(NOON));
    assert_eq!(connection["edenred"]["failing_since"], Value::Null);

    world.change(|fake| fake.instead.clear());
    world.sync().await;
    let connection = world.connection().await;
    assert_eq!(connection["edenred"]["maintenance_since"], Value::Null);
    assert_eq!(connection["last_error"], Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_sync_asked_for_at_night_leaves_no_failure(pool: PgPool) {
    let world = world(pool).await;
    let connected = world.connect_with_history().await;
    world.set_now("2026-12-10T03:00:00Z");
    world.instead(PIN_SIGN_IN, StatusCode::BAD_GATEWAY, json!({}));
    let path = format!(
        "/api/connections/{}/sync",
        connected["connection_id"].as_str().unwrap()
    );
    let answer = world.call(Method::POST, &path, None).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let failed = answer
        .body
        .as_array()
        .unwrap()
        .iter()
        .find(|run| run["trigger"] == "on_demand")
        .unwrap();
    assert_eq!(failed["error"], "maintenance");
    let connection = world.connection().await;
    assert_eq!(connection["last_error"], Value::Null);
    assert_eq!(connection["edenred"]["failing_since"], Value::Null);
    // At most every 15 minutes, as a bank.
    let answer = world.call(Method::POST, &path, None).await;
    assert_eq!(answer.status, StatusCode::TOO_MANY_REQUESTS);
    assert_error(&answer.body, "sync_too_soon");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_answer_that_changed_is_an_error_the_third_time(pool: PgPool) {
    let world = world(pool).await;
    world.connect_with_history().await;
    world.instead(MOVEMENTS, StatusCode::OK, json!({ "data": { "other": 1 } }));
    for status in ["active", "active", "error"] {
        world.sync().await;
        let connection = world.connection().await;
        assert_eq!(connection["status"], status);
        assert_eq!(connection["last_error"], "edenred_changed");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_code_asked_again_stops_until_the_person_signs_in(pool: PgPool) {
    let world = world(pool).await;
    let connected = world.connect_with_history().await;
    let id = connected["connection_id"].as_str().unwrap();
    world.change(|fake| fake.pin_challenge = true);
    world.sync().await;
    let connection = world.connection().await;
    assert_eq!(connection["status"], "reauth_required");
    assert_eq!(connection["last_error"], "reauth_required");
    assert_eq!(connection["edenred"]["email"], EMAIL);
    assert_eq!(connection["edenred"]["next_sync_at"], Value::Null);

    // Nothing calls Edenred any more, asked or not.
    let calls = world.seen().len();
    world.set_now("2026-12-10T12:00:00Z");
    assert_eq!(world.scheduled().await, 0);
    let path = format!("/api/connections/{id}/sync");
    let answer = world.call(Method::POST, &path, None).await;
    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_error(&answer.body, "edenred_sign_in_again");
    assert_eq!(world.seen().len(), calls);

    // The three steps again, from the connection: it goes on where it was.
    world.change(|fake| fake.pin_challenge = false);
    world.moves(movement(
        "2026-12-10T09:00:00.000+0000",
        LUNCH,
        "-1.05",
        "180.00",
    ));
    let answer = world.sign_in_again(id).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    assert_eq!(answer.body["connection_id"], id);
    assert_eq!(answer.body["accounts"][0]["existing"], true);
    world.service.settled().await;
    let connection = world.connection().await;
    assert_eq!(connection["status"], "active");
    assert_eq!(connection["last_error"], Value::Null);
    assert_eq!(world.count("connections").await, 1);
    assert_eq!(world.count("transactions").await, 4);
    assert_eq!(world.account().await["balance_minor"], 18_000);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_refused_pin_is_not_tried_twice(pool: PgPool) {
    let world = world(pool).await;
    world.connect_with_history().await;
    world.instead(PIN_SIGN_IN, StatusCode::UNAUTHORIZED, json!({}));
    let before = world.calls(PIN_SIGN_IN);
    world.sync().await;
    assert_eq!(world.calls(PIN_SIGN_IN), before + 1);
    assert_eq!(world.connection().await["status"], "reauth_required");
}

#[sqlx::test(migrations = "../../migrations")]
async fn another_login_does_not_sign_a_connection_in(pool: PgPool) {
    let world = world(pool).await;
    let connected = world.connect_with_history().await;
    let id = connected["connection_id"].as_str().unwrap();
    world.change(|fake| {
        fake.cards = json!([{ "id": "invented-card-3003", "number": "5xxx xxxx xxxx 9999",
            "status": "ACTIVE",
            "product": { "name": "Edenred Refeição", "productType": "RESTAURANT" } }]);
    });
    let answer = world.sign_in_again(id).await;
    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_error(&answer.body, "edenred_other_login");
    assert_eq!(world.count("accounts").await, 1);

    // Nor does a connection that isn't there.
    let body = json!({ "email": EMAIL, "password": PASSWORD, "connection_id": Uuid::nil() });
    let answer = world
        .call(Method::POST, "/api/edenred/setup", Some(body))
        .await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_card_that_is_gone_is_kept_and_a_new_one_gets_an_account(pool: PgPool) {
    let world = world(pool).await;
    let connected = world.connect_with_history().await;
    let old = connected["accounts"][0]["id"].clone();
    world.change(|fake| {
        fake.cards = json!([{ "id": "invented-card-3003", "number": "5xxx xxxx xxxx 9999",
            "status": "ACTIVE",
            "product": { "name": "Edenred Refeição", "productType": "RESTAURANT" } }]);
    });
    world.sync().await;
    let accounts = world.get("/api/accounts").await;
    assert_eq!(accounts.as_array().unwrap().len(), 2);
    assert_eq!(accounts[0]["id"], old);
    assert_eq!(accounts[0]["shared"], false, "no longer on Edenred");
    assert_eq!(accounts[0]["transactions"], 3);
    assert_eq!(accounts[1]["name"], "Refeição •••• 9999");
    assert_eq!(accounts[1]["shared"], true);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_card_that_is_refused_does_not_stop_the_connection(pool: PgPool) {
    let world = world(pool).await;
    world.connect_with_history().await;
    world.instead(MOVEMENTS, StatusCode::FORBIDDEN, json!({}));
    world.sync().await;
    assert_eq!(world.connection().await["status"], "active");
    let refused: i64 =
        sqlx::query_scalar("SELECT count(*) FROM sync_runs WHERE error = 'card_refused'")
            .fetch_one(&world.pool)
            .await
            .unwrap();
    assert_eq!(refused, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn removing_erases_what_signs_in_and_keeps_the_history(pool: PgPool) {
    let world = world(pool).await;
    let connected = world.connect_with_history().await;
    let path = format!(
        "/api/edenred/connections/{}",
        connected["connection_id"].as_str().unwrap()
    );
    let answer = world.call(Method::DELETE, &path, None).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT, "{}", answer.body);
    assert_eq!(world.count("edenred_connections").await, 0);
    assert_eq!(world.get("/api/connections").await, json!([]));
    let sealed: i64 =
        sqlx::query_scalar("SELECT count(*) FROM accounts WHERE uid_sealed IS NOT NULL")
            .fetch_one(&world.pool)
            .await
            .unwrap();
    assert_eq!(sealed, 0);
    assert_eq!(world.account().await["transactions"], 3);
    let calls = world.seen().len();
    world.set_now("2026-12-10T12:00:00Z");
    assert_eq!(world.scheduled().await, 0);
    assert_eq!(world.seen().len(), calls);
    let answer = world.call(Method::DELETE, &path, None).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);

    // The same card connected again goes on in the same account.
    let again = world.connect().await;
    assert_eq!(again["accounts"][0]["id"], connected["accounts"][0]["id"]);
    assert_eq!(world.count("transactions").await, 3);
    assert_eq!(world.get("/api/connections").await[0]["removed"], false);
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_its_owner_removes_or_renews_a_connection(pool: PgPool) {
    let world = world(pool).await;
    let connected = world.connect_with_history().await;
    let id = connected["connection_id"].as_str().unwrap();
    world
        .execute("INSERT INTO users (id, name, email) VALUES ('00000000-0000-4000-8000-0000000000ff', 'Sam', 'sam@example.com')")
        .await;
    world
        .execute("UPDATE sessions SET user_id = '00000000-0000-4000-8000-0000000000ff'")
        .await;
    let path = format!("/api/edenred/connections/{id}");
    let answer = world.call(Method::DELETE, &path, None).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    let path = format!("/api/connections/{id}/sync");
    let answer = world.call(Method::POST, &path, None).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    let body = json!({ "email": EMAIL, "password": PASSWORD, "connection_id": id });
    let answer = world
        .call(Method::POST, "/api/edenred/setup", Some(body))
        .await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    assert_eq!(world.count("edenred_connections").await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_top_up_is_income_and_never_a_transfer_nor_the_salary(pool: PgPool) {
    let world = world(pool).await;
    // The same amount leaves another account on the day of a top-up.
    let checking = json!({ "name": "Daily", "kind": "checking", "currency": "EUR",
                           "balance_minor": 100_000 });
    let daily = world
        .call(Method::POST, "/api/accounts", Some(checking))
        .await;
    let rent = json!({ "account_id": daily.body["id"], "booked_on": "2026-12-01",
                       "amount_minor": -17_600, "description": "Coincidence" });
    let rent = world
        .call(Method::POST, "/api/transactions", Some(rent))
        .await;
    assert_eq!(rent.status, StatusCode::CREATED, "{}", rent.body);
    world.change(|fake| {
        fake.movements = vec![
            movement("2026-12-01T08:00:00.000+0000", TOP_UP, "176.00", "528.00"),
            movement("2026-11-02T08:00:00.000+0000", TOP_UP, "176.00", "352.00"),
            movement("2026-10-01T08:00:00.000+0000", TOP_UP, "176.00", "176.00"),
        ];
    });
    world.connect().await;
    let all = world.get("/api/transactions").await;
    let all = all.as_array().unwrap();
    assert_eq!(all.len(), 4);
    for tx in all {
        assert_eq!(tx["transfer"], Value::Null, "{tx}");
        let income = tx["amount_minor"] == 17_600;
        // Only a meal card's movement says what was left on the card.
        assert_eq!(tx.get("meal_card").is_some(), income, "{tx}");
        assert_eq!(tx["flow"], if income { "income" } else { "expense" });
    }
    let month = world.get("/api/month?today=2026-12-18").await;
    assert_eq!(month["month"]["signals"]["suggestion"], Value::Null);
}
