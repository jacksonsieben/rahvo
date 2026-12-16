//! A pretend OpenID Connect provider, so a preview can show signing in with one
//! without real accounts or secrets. Only the Dockerfile's `preview` target and
//! the tests (`tests/oauth.rs`) have it; never put it on a real server: it
//! believes whatever the browser says.
//!
//! The person picks who they are on `deploy/preview/provider.html`, which the
//! API serves with the app. The page makes the code: base64url JSON with the
//! claims and the PKCE challenge, so this server keeps nothing.
//!
//! Listens on [`LISTEN`], inside the container only.

use std::{
    collections::HashMap,
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Form, Json, Router,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const LISTEN: &str = "127.0.0.1:8081";
pub const CLIENT_ID: &str = "rahvo-preview";
/// Not a secret: this provider only exists next to fake data.
pub const CLIENT_SECRET: &str = "rahvo preview only";

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let listener = tokio::net::TcpListener::bind(LISTEN)
        .await
        .expect("the preview provider's port is free");
    axum::serve(listener, router(format!("http://{LISTEN}")))
        .await
        .expect("the preview provider runs");
}

/// The provider whose issuer is `issuer`, the address it is served at.
pub fn router(issuer: String) -> Router {
    let document = json!({
        "issuer": issuer,
        // On the API's own origin: the browser can't reach this server.
        "authorization_endpoint": "/preview-provider.html",
        "token_endpoint": format!("{issuer}/token"),
        "token_endpoint_auth_methods_supported": ["client_secret_post"],
    });
    Router::new()
        .route(
            "/.well-known/openid-configuration",
            get(move || async move { Json(document) }),
        )
        .route(
            "/token",
            post(move |Form(form): Form<HashMap<String, String>>| async move {
                token(&issuer, &form)
            }),
        )
}

fn token(issuer: &str, form: &HashMap<String, String>) -> Response {
    let field = |name: &str| form.get(name).map(String::as_str).unwrap_or_default();
    if field("client_id") != CLIENT_ID || field("client_secret") != CLIENT_SECRET {
        return refuse("invalid_client");
    }
    let code: Option<Value> = URL_SAFE_NO_PAD
        .decode(field("code"))
        .ok()
        .and_then(|json| serde_json::from_slice(&json).ok());
    let Some(code) = code else {
        return refuse("invalid_grant");
    };
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(field("code_verifier").as_bytes()));
    if field("grant_type") != "authorization_code" || code["challenge"] != challenge.as_str() {
        return refuse("invalid_grant");
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    let mut claims = json!({ "iss": issuer, "aud": CLIENT_ID, "exp": now + 300 });
    if let Some(given) = code["claims"].as_object() {
        for (name, value) in given {
            claims[name] = value.clone();
        }
    }
    let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
    // Unsigned, as its header says.
    let id_token = format!("{}.{}.", part(&json!({ "alg": "none" })), part(&claims));
    Json(json!({ "access_token": "unused", "token_type": "Bearer", "id_token": id_token }))
        .into_response()
}

fn refuse(error: &str) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": error }))).into_response()
}
