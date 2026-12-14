//! The API without a database: routing and the JSON error shape.

mod common;

use std::time::Duration;

use axum::http::{Method, StatusCode};
use common::{assert_error, send};
use rahvo_api::{AppState, app};
use sqlx::postgres::PgPoolOptions;

/// A pool that never reaches a database: port 1 on loopback refuses connections.
fn unreachable_db() -> AppState {
    let pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(500))
        .connect_lazy("postgres://rahvo:rahvo@127.0.0.1:1/rahvo")
        .unwrap();
    AppState::new(pool)
}

#[tokio::test]
async fn unknown_route_is_a_json_404() {
    let (status, body) = send(app(unreachable_db()), Method::GET, "/nope").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");
    assert_eq!(body["error"]["message"], "No route for GET /nope");
}

#[tokio::test]
async fn wrong_method_is_a_json_405() {
    let (status, body) = send(app(unreachable_db()), Method::POST, "/health").await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_error(&body, "method_not_allowed");
}

#[tokio::test]
async fn health_without_database_is_a_json_503() {
    let (status, body) = send(app(unreachable_db()), Method::GET, "/health").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_error(&body, "unavailable");
}

/// Every private route answers 401 without a session, before it reaches the
/// database.
#[tokio::test]
async fn private_routes_need_a_session() {
    for (method, path) in [
        (Method::GET, "/api/me"),
        (Method::DELETE, "/api/session"),
        (Method::POST, "/api/users"),
    ] {
        let (status, body) = send(app(unreachable_db()), method.clone(), path).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
        assert_error(&body, "unauthorized");
    }
}

#[tokio::test]
async fn an_unknown_api_route_is_a_404_even_without_a_session() {
    let (status, body) = send(app(unreachable_db()), Method::GET, "/api/nope").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");
}

#[tokio::test]
async fn a_body_that_is_not_json_is_a_json_error() {
    let (status, body) = send(app(unreachable_db()), Method::POST, "/api/session").await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_error(&body, "bad_request");
}

/// Sign-up is closed unless the server opens it: refused before the database.
#[tokio::test]
async fn sign_up_is_closed_by_default() {
    let app = app(unreachable_db());
    let answer = common::call(
        &app,
        Method::POST,
        "/api/sign-up",
        None,
        Some(serde_json::json!({ "name": "Mia", "email": "mia@example.com", "password": "a long passphrase" })),
    )
    .await;
    assert_eq!(answer.status, StatusCode::FORBIDDEN);
    assert_error(&answer.body, "sign_up_closed");
}
