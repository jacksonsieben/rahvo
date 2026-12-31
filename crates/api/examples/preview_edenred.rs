//! A pretend Edenred, so a preview can show connecting a meal card without a
//! real one. Only the Dockerfile's `preview` target has it; never put it on a
//! real server.
//!
//! Any e-mail signs in with [`PASSWORD`]; the code is always [`CODE`] and the
//! PIN [`PIN`]. Step 2 needs step 1's cookie, as Edenred's does. The login has
//! a meal card and a card Rahvo doesn't support. All of it is invented.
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
use serde_json::{Value, json};

pub const LISTEN: &str = "127.0.0.1:8084";

/// None of these is a secret: they open the invented login here.
pub const PASSWORD: &str = "preview-password";
pub const CODE: &str = "123456";
pub const PIN: &str = "1234";

/// What Rahvo is given, as Edenred gives it.
const STEP_TWO_TOKEN: &str = "preview-step-two-token";
const PIN_TOKEN: &str = "preview-pin-token";
const REMEMBER: &str = "preview-remember-me";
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
            data(json!({ "value": REMEMBER }))
        }
        (Method::POST, "/authenticate/pin") => {
            if body["userId"] != REMEMBER || body["password"] != PIN {
                return refuse(StatusCode::UNAUTHORIZED, "Invalid PIN");
            }
            data(json!({ "token": PIN_TOKEN }))
        }
        (Method::GET, "/protected/card/list") => {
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
        _ => refuse(StatusCode::NOT_FOUND, "Not found"),
    }
}
