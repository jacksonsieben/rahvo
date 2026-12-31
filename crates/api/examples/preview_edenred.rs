//! A pretend Edenred, so a preview can show connecting a meal card without a
//! real one. Only the Dockerfile's `preview` target has it; never put it on a
//! real server.
//!
//! Any e-mail signs in with [`PASSWORD`]; the code is always [`CODE`] and the
//! PIN [`PIN`]. Step 2 needs step 1's cookie, as Edenred's does. The login has
//! a meal card and a card Rahvo doesn't support. All of it is invented.
//!
//! Three e-mails show what goes wrong, whatever their domain: [`DOWN`]`@` finds
//! Edenred in maintenance, [`OTHER`]`@` is a login with another card, and
//! [`AGAIN`]`@` connects and syncs once, then is asked for the e-mail code again.
//!
//! The meal card gives its last 60 movements, up to now: see [`movements`].
//!
//! Listens on [`LISTEN`], inside the container only.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use axum::{
    Json, Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Datelike, Days, SecondsFormat, Utc, Weekday};
use serde_json::{Value, json};

pub const LISTEN: &str = "127.0.0.1:8084";

/// None of these is a secret: they open the invented login here.
pub const PASSWORD: &str = "preview-password";
pub const CODE: &str = "123456";
pub const PIN: &str = "1234";

/// What comes before the `@` of the e-mails that show what goes wrong.
pub const DOWN: &str = "down";
pub const OTHER: &str = "other";
pub const AGAIN: &str = "again";
/// How often [`AGAIN`] signs in with the PIN: at the setup, and for one sync.
const SIGN_INS: u32 = 2;

/// What Rahvo is given, as Edenred gives it.
const STEP_TWO_TOKEN: &str = "preview-step-two-token";
const PIN_TOKEN: &str = "preview-pin-token";
const OTHER_PIN_TOKEN: &str = "preview-other-pin-token";
const REMEMBER: &str = "preview-remember-me";
const REMEMBER_OTHER: &str = "preview-remember-other";
const REMEMBER_AGAIN: &str = "preview-remember-again";
const QUERY: &str = "appVersion=4.2.9&appType=ANDROID&channel=MOBILE";
const BASE: &str = "/edenred-customer/v2";

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let listener = tokio::net::TcpListener::bind(LISTEN)
        .await
        .expect("the preview Edenred's port is free");
    axum::serve(listener, router())
        .await
        .expect("the preview Edenred runs");
}

/// Cookie sessions given, and the `challengeId` of each.
#[derive(Default)]
struct Sessions {
    given: u64,
    challenges: HashMap<String, String>,
    /// How often [`AGAIN`] signed in with the PIN since its last setup.
    sign_ins: u32,
}

/// The part of the app's API that Rahvo calls, under [`BASE`].
pub fn router() -> Router {
    Router::new()
        .fallback(answer)
        .with_state(Arc::new(Mutex::new(Sessions::default())))
}

fn data(value: Value) -> Response {
    Json(json!({ "data": value })).into_response()
}

/// Whether an e-mail is the one of `name`.
fn is(email: &Value, name: &str) -> bool {
    email
        .as_str()
        .and_then(|email| email.split_once('@'))
        .is_some_and(|(before, _)| before == name)
}

fn refuse(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "message": message }))).into_response()
}

async fn answer(
    State(sessions): State<Arc<Mutex<Sessions>>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if uri.query() != Some(QUERY) {
        return refuse(StatusCode::BAD_REQUEST, "Unsupported app version");
    }
    let header_of = |name: header::HeaderName| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    };
    let authorization = header_of(header::AUTHORIZATION);
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let path = uri.path().strip_prefix(BASE).unwrap_or("");
    let mut sessions = sessions.lock().unwrap();
    match (method, path) {
        (Method::POST, "/authenticate/default") => {
            if is(&body["userId"], DOWN) {
                return StatusCode::BAD_GATEWAY.into_response();
            }
            if !body["userId"].as_str().is_some_and(|id| id.contains('@'))
                || body["password"] != PASSWORD
            {
                return refuse(StatusCode::UNAUTHORIZED, "Invalid credentials");
            }
            sessions.given += 1;
            let session = format!("preview-{}", sessions.given);
            let challenge = format!("preview-challenge-{}", sessions.given);
            sessions
                .challenges
                .insert(session.clone(), challenge.clone());
            let mut response = data(json!({ "challengeId": challenge }));
            let cookie = format!("SESSION={session}; Path=/; Secure; HttpOnly");
            response
                .headers_mut()
                .insert(header::SET_COOKIE, cookie.parse().unwrap());
            response
        }
        (Method::POST, "/authenticate/default/challenge") => {
            let session = header_of(header::COOKIE).and_then(|line| {
                line.split("; ")
                    .find_map(|pair| pair.strip_prefix("SESSION=").map(str::to_owned))
            });
            let challenge = session.and_then(|session| sessions.challenges.get(&session).cloned());
            if challenge
                .is_none_or(|challenge| body["authenticationMfaProcessId"] != challenge.as_str())
            {
                return refuse(StatusCode::CONFLICT, "Conflict");
            }
            if body["token"] != CODE {
                return refuse(StatusCode::BAD_REQUEST, "Invalid code");
            }
            data(json!({ "token": STEP_TWO_TOKEN }))
        }
        (Method::POST, "/protected/pin") => {
            if authorization.as_deref() != Some(STEP_TWO_TOKEN) {
                return refuse(StatusCode::UNAUTHORIZED, "Unauthorized");
            }
            if body["password"] != PIN {
                return refuse(StatusCode::BAD_REQUEST, "Invalid PIN");
            }
            let remember = if is(&body["userId"], OTHER) {
                REMEMBER_OTHER
            } else if is(&body["userId"], AGAIN) {
                sessions.sign_ins = 0;
                REMEMBER_AGAIN
            } else {
                REMEMBER
            };
            data(json!({ "value": remember }))
        }
        (Method::POST, "/authenticate/pin") => {
            let remember = body["userId"].as_str().unwrap_or("");
            if ![REMEMBER, REMEMBER_OTHER, REMEMBER_AGAIN].contains(&remember)
                || body["password"] != PIN
            {
                return refuse(StatusCode::UNAUTHORIZED, "Invalid PIN");
            }
            if remember == REMEMBER_OTHER {
                return data(json!({ "token": OTHER_PIN_TOKEN }));
            }
            if remember == REMEMBER_AGAIN {
                sessions.sign_ins += 1;
                if sessions.sign_ins > SIGN_INS {
                    return data(json!({ "challengeId": "preview-challenge-again" }));
                }
            }
            data(json!({ "token": PIN_TOKEN }))
        }
        (Method::GET, "/protected/card/list") => {
            if authorization.as_deref() == Some(OTHER_PIN_TOKEN) {
                return data(json!([
                    { "id": 900_003, "number": "5xxx xxxx xxxx 5570", "status": "ACTIVE",
                      "product": { "name": "Edenred Refeição", "productType": "RESTAURANT" } },
                ]));
            }
            if authorization.as_deref() != Some(PIN_TOKEN) {
                return refuse(StatusCode::UNAUTHORIZED, "Unauthorized");
            }
            data(json!([
                { "id": 900_001, "number": "5xxx xxxx xxxx 4821", "status": "ACTIVE",
                  "product": { "name": "Edenred Refeição", "productType": "RESTAURANT" } },
                { "id": 900_002, "number": "5xxx xxxx xxxx 7310", "status": "ACTIVE",
                  "product": { "name": "Edenred Educação", "productType": "EDUCATION" } },
            ]))
        }
        (Method::GET, "/protected/card/900001/accountmovement") => {
            if authorization.as_deref() != Some(PIN_TOKEN) {
                return refuse(StatusCode::UNAUTHORIZED, "Unauthorized");
            }
            data(movements(Utc::now()))
        }
        (Method::GET, "/protected/card/900003/accountmovement") => {
            if authorization.as_deref() != Some(OTHER_PIN_TOKEN) {
                return refuse(StatusCode::UNAUTHORIZED, "Unauthorized");
            }
            data(movements(Utc::now()))
        }
        _ => refuse(StatusCode::NOT_FOUND, "Not found"),
    }
}

/// The most movements Edenred gives.
const MOST: usize = 60;
/// The day the pretend card was first loaded, long before any preview.
const FIRST_DAY: &str = "2026-01-01T00:00:00Z";

/// What the card holds, and its last movements at `now`, the newest first: 176.00
/// on the first of the month, and from Monday to Friday a lunch, or on Fridays the
/// supermarket. They are the same at every call, so a sync finds the ones it has;
/// a new day brings a new one.
fn movements(now: DateTime<Utc>) -> Value {
    let first: DateTime<Utc> = FIRST_DAY.parse().expect("a time");
    let mut balance = 0_i64;
    let mut all: Vec<Value> = Vec::new();
    let mut add = |at: DateTime<Utc>, name: &str, mcc: &str, amount: i64| {
        if at > now {
            return;
        }
        balance += amount;
        let number = |cents: i64| cents as f64 / 100.0;
        all.push(json!({
            "transactionDate": at
                .to_rfc3339_opts(SecondsFormat::Millis, true)
                .replace('Z', "+0000"),
            "transactionType": if amount > 0 { 4040 } else { 4010 },
            "transactionName": name,
            "amount": number(amount),
            "balance": number(balance),
            "mcc": mcc,
        }));
    };
    let days = (now - first).num_days().unsigned_abs();
    for days in 0..=days {
        let day = first + Days::new(days);
        let hour = |hour: i64| day + chrono::TimeDelta::minutes(hour * 60 + 7);
        if day.day() == 1 {
            add(hour(8), "Carregamento", "0", 17_600);
        }
        let varies = i64::from(day.day() % 5) * 35;
        match day.weekday() {
            Weekday::Sat | Weekday::Sun => {}
            Weekday::Fri => add(
                hour(18),
                "Compra: MERCADO EXEMPLO 9999-999 VILA EXEMPLO",
                "5411",
                -905 - varies,
            ),
            _ => add(
                hour(12),
                "Compra: CANTINA DO BAIRRO 9999-999 VILA EXEMPLO",
                "5812",
                -640 - varies,
            ),
        }
    }
    let available = all
        .last()
        .map_or(json!(0), |newest| newest["balance"].clone());
    all.reverse();
    all.truncate(MOST);
    json!({ "account": { "availableBalance": available }, "movementList": all })
}
