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
        (Method::PATCH, "/api/me"),
        (Method::PUT, "/api/me/password"),
        (Method::DELETE, "/api/session"),
        (Method::POST, "/api/users"),
        (Method::GET, "/api/month"),
        (Method::GET, "/api/open-banking"),
        (Method::GET, "/api/accounts"),
        (Method::GET, "/api/transactions"),
        (Method::GET, "/api/plan-items"),
        (Method::DELETE, "/api/main-income"),
        (Method::PUT, "/api/periods/2026-12-01/carry"),
        (Method::PUT, "/api/period-starts/2026-12-01"),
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

/// Rahvo's Android and desktop apps call the API from their own origin: the
/// browser in them asks first, and the API says yes to them and no one else.
#[tokio::test]
async fn the_apps_may_call_the_api_from_their_origin() {
    let app = app(unreachable_db());
    for origin in ["tauri://localhost", "http://tauri.localhost"] {
        let answer = common::call_with(
            &app,
            Method::OPTIONS,
            "/api/session",
            &[
                ("origin", origin),
                ("access-control-request-method", "POST"),
                (
                    "access-control-request-headers",
                    "content-type,rahvo-client",
                ),
            ],
            None,
        )
        .await;
        assert!(answer.status.is_success(), "{origin}: {}", answer.status);
        assert_eq!(answer.headers["access-control-allow-origin"], origin);
        let allowed = answer.headers["access-control-allow-headers"]
            .to_str()
            .unwrap();
        assert!(allowed.contains("authorization"), "{allowed}");
        assert!(allowed.contains("content-type"), "{allowed}");
        assert!(allowed.contains("rahvo-client"), "{allowed}");
        let methods = answer.headers["access-control-allow-methods"]
            .to_str()
            .unwrap();
        for method in ["GET", "POST", "PUT", "PATCH", "DELETE"] {
            assert!(methods.contains(method), "{methods}");
        }
        // The session travels as a bearer token, never as a cross-site cookie.
        assert!(
            !answer
                .headers
                .contains_key("access-control-allow-credentials")
        );
    }

    // An answer to the app shows it the session and Retry-After headers.
    let answer = common::call_with(
        &app,
        Method::GET,
        "/api/me",
        &[("origin", "tauri://localhost")],
        None,
    )
    .await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        answer.headers["access-control-allow-origin"],
        "tauri://localhost"
    );
    let exposed = answer.headers["access-control-expose-headers"]
        .to_str()
        .unwrap();
    assert!(exposed.contains("rahvo-session"), "{exposed}");
    assert!(exposed.contains("retry-after"), "{exposed}");
}

#[tokio::test]
async fn other_origins_get_no_cors_headers() {
    let app = app(unreachable_db());
    for origin in ["https://evil.example", "tauri://localhost.evil.example"] {
        let answer = common::call_with(
            &app,
            Method::OPTIONS,
            "/api/session",
            &[
                ("origin", origin),
                ("access-control-request-method", "POST"),
            ],
            None,
        )
        .await;
        assert!(
            !answer.headers.contains_key("access-control-allow-origin"),
            "{origin}"
        );
    }
}

/// `Authorization` other than `Bearer` is no session: 401, before the database.
#[tokio::test]
async fn another_authorization_scheme_is_no_session() {
    let app = app(unreachable_db());
    let answer = common::call_with(
        &app,
        Method::GET,
        "/api/me",
        &[("authorization", "Basic YWxleDpwdw==")],
        None,
    )
    .await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
    assert_error(&answer.body, "unauthorized");
}
