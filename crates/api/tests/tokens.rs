//! Personal access tokens, which only read (issue #124), against Postgres (see
//! `db.rs` for `DATABASE_URL`): a token reads its owner's data and nobody
//! else's, every write with it is refused, an expired or revoked one opens
//! nothing, and each use is recorded.

mod common;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use common::{Answer, assert_error, call, call_with};
use rahvo_api::{AppState, app};
use serde_json::{Value, json};
use sqlx::PgPool;

struct User<'a> {
    app: &'a Router,
    cookie: String,
}

impl User<'_> {
    async fn send(&self, method: Method, path: &str, body: Option<Value>) -> Answer {
        call(self.app, method, path, Some(&self.cookie), body).await
    }

    async fn does(&self, method: Method, path: &str, body: Option<Value>) -> Value {
        let answer = self.send(method, path, body).await;
        assert!(
            answer.status.is_success(),
            "{path}: {} {}",
            answer.status,
            answer.body
        );
        answer.body
    }

    async fn add(&self, path: &str, body: Value) -> String {
        self.does(Method::POST, path, Some(body)).await["id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn checking(&self, name: &str) -> String {
        self.add(
            "/api/accounts?today=2026-10-01",
            json!({ "name": name, "kind": "checking", "currency": "EUR",
                    "balance_minor": 500_000 }),
        )
        .await
    }

    async fn write(&self, account: &str, what: &str) -> String {
        self.add(
            "/api/transactions",
            json!({ "account_id": account, "booked_on": "2026-10-02", "amount_minor": -1_250,
                    "description": what, "counterparty_name": null, "plan_item_id": null,
                    "flow": null }),
        )
        .await
    }

    /// A new token; returns its body (`token`, `secret`).
    async fn token(&self, name: &str, days: Option<u32>) -> Value {
        let answer = self
            .send(
                Method::POST,
                "/api/me/tokens",
                Some(json!({ "name": name, "days": days })),
            )
            .await;
        assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
        answer.body
    }

    async fn tokens(&self) -> Vec<Value> {
        self.does(Method::GET, "/api/me/tokens", None)
            .await
            .as_array()
            .unwrap()
            .clone()
    }
}

fn server(pool: PgPool) -> Router {
    let state = AppState::new(pool);
    state.setup.set("K7QM-4TPA");
    app(state)
}

async fn two_users(app: &Router) -> (User<'_>, User<'_>) {
    let setup = json!({ "code": "k7qm 4tpa", "name": "Alex Doe", "email": "alex@example.com",
                        "password": "a long admin passphrase" });
    let answer = call(app, Method::POST, "/api/setup", None, Some(setup)).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    let alex = User {
        app,
        cookie: answer.session_cookie(),
    };
    let rui = json!({ "name": "Rui", "email": "rui@example.com",
                      "password": "another long passphrase" });
    alex.add("/api/users", rui.clone()).await;
    let answer = call(app, Method::POST, "/api/session", None, Some(rui)).await;
    let rui = User {
        app,
        cookie: answer.session_cookie(),
    };
    (alex, rui)
}

/// A request with the token as `Authorization: Bearer`, and nothing else.
async fn with_token(
    app: &Router,
    secret: &str,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> Answer {
    let bearer = format!("Bearer {secret}");
    call_with(app, method, path, &[("authorization", &bearer)], body).await
}

fn secret(created: &Value) -> String {
    created["secret"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_token_reads_what_its_owner_sees(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let main = alex.checking("Main").await;
    let coffee = alex.write(&main, "Coffee").await;
    let created = alex.token("Support", None).await;
    let secret = secret(&created);
    assert!(secret.starts_with("rahvo_pat_"), "{secret}");
    assert_eq!(created["token"]["name"], "Support");
    assert_eq!(created["token"]["status"], "active");
    assert_eq!(created["token"]["last_use"], Value::Null);

    for path in [
        "/api/me".to_owned(),
        "/api/accounts".to_owned(),
        "/api/transactions".to_owned(),
        "/api/rules".to_owned(),
        "/api/category-rules".to_owned(),
        "/api/transfers/rejected".to_owned(),
        "/api/month?today=2026-10-15".to_owned(),
        format!("/api/transactions/{coffee}/history"),
        format!("/api/transactions/{coffee}/category-rules"),
        format!("/api/transactions/{coffee}/rule"),
    ] {
        let answer = with_token(&app, &secret, Method::GET, &path, None).await;
        assert_eq!(answer.status, StatusCode::OK, "{path}: {}", answer.body);
    }
    // Why a transaction is (not) a transfer reads too: here, it matched none.
    let why = format!("/api/transactions/{coffee}/transfer");
    let answer = with_token(&app, &secret, Method::GET, &why, None).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND, "{}", answer.body);
    assert_error(&answer.body, "not_found");
    let me = with_token(&app, &secret, Method::GET, "/api/me", None).await;
    assert_eq!(me.body["email"], "alex@example.com");
    assert_eq!(me.body["signed_in_with"], Value::Null);
    let accounts = with_token(&app, &secret, Method::GET, "/api/accounts", None).await;
    assert!(
        accounts.body.to_string().contains(&main),
        "{}",
        accounts.body
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn every_write_with_a_token_is_refused(pool: PgPool) {
    let app = server(pool.clone());
    let (alex, _) = two_users(&app).await;
    let main = alex.checking("Main").await;
    let coffee = alex.write(&main, "Coffee").await;
    let created = alex.token("Support", None).await;
    let secret = secret(&created);
    let token_id = created["token"]["id"].as_str().unwrap().to_owned();

    let account = json!({ "name": "Other", "kind": "checking", "currency": "EUR",
                          "balance_minor": 0 });
    let writes = [
        (Method::POST, "/api/accounts".to_owned(), Some(account)),
        (
            Method::PATCH,
            format!("/api/accounts/{main}"),
            Some(json!({ "name": "X" })),
        ),
        (Method::DELETE, format!("/api/transactions/{coffee}"), None),
        (
            Method::PUT,
            format!("/api/transactions/{coffee}/flow"),
            Some(json!({})),
        ),
        (
            Method::PATCH,
            "/api/me".to_owned(),
            Some(json!({ "name": "Mallory" })),
        ),
        (Method::PUT, "/api/me/password".to_owned(), Some(json!({}))),
        (Method::POST, "/api/users".to_owned(), Some(json!({}))),
        (
            Method::POST,
            "/api/me/tokens".to_owned(),
            Some(json!({ "name": "More" })),
        ),
        (Method::DELETE, format!("/api/me/tokens/{token_id}"), None),
        (Method::DELETE, "/api/session".to_owned(), None),
        (Method::POST, "/api/me/email/code".to_owned(), None),
    ];
    for (method, path, body) in writes {
        let answer = with_token(&app, &secret, method.clone(), &path, body).await;
        assert_eq!(answer.status, StatusCode::FORBIDDEN, "{method} {path}");
        assert_error(&answer.body, "read_only_token");
    }

    // Nothing changed: one account, one token, still active, Alex's name.
    let accounts = alex.does(Method::GET, "/api/accounts", None).await;
    assert!(!accounts.to_string().contains("Other"), "{accounts}");
    let me = alex.does(Method::GET, "/api/me", None).await;
    assert_eq!(me["name"], "Alex Doe");
    let tokens = alex.tokens().await;
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0]["status"], "active");
    let voided: bool =
        sqlx::query_scalar("SELECT voided_at IS NOT NULL FROM transactions WHERE id = $1::uuid")
            .bind(&coffee)
            .fetch_one(&pool)
            .await
            .unwrap_or(false);
    assert!(!voided);

    // The refused writes are recorded as such, and the token still reads.
    assert_eq!(tokens[0]["uses"], 11);
    assert_eq!(tokens[0]["last_use"]["refused"], true);
    let read = with_token(&app, &secret, Method::GET, "/api/accounts", None).await;
    assert_eq!(read.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_revoked_or_expired_token_opens_nothing(pool: PgPool) {
    let app = server(pool.clone());
    let (alex, _) = two_users(&app).await;
    let revoked = alex.token("Revoked", None).await;
    let expired = alex.token("Expired", Some(1)).await;
    let id = revoked["token"]["id"].as_str().unwrap();

    let out = alex
        .send(Method::DELETE, &format!("/api/me/tokens/{id}"), None)
        .await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);
    let answer = with_token(&app, &secret(&revoked), Method::GET, "/api/me", None).await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
    assert_error(&answer.body, "unauthorized");
    // Revoking again is fine, and keeps the first time.
    let first: Value = alex.tokens().await[1]["revoked_at"].clone();
    let again = alex
        .send(Method::DELETE, &format!("/api/me/tokens/{id}"), None)
        .await;
    assert_eq!(again.status, StatusCode::NO_CONTENT);
    assert_eq!(alex.tokens().await[1]["revoked_at"], first);

    // A day and a minute later.
    sqlx::query(
        "UPDATE access_tokens SET created_at = created_at - interval '1 day 1 minute',
                                  expires_at = expires_at - interval '1 day 1 minute'
         WHERE name = 'Expired'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let answer = with_token(&app, &secret(&expired), Method::GET, "/api/accounts", None).await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
    // A write with a dead token is 401 too, not a hint that it exists.
    let answer = with_token(&app, &secret(&expired), Method::POST, "/api/accounts", None).await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);

    let tokens = alex.tokens().await;
    let statuses: Vec<&Value> = tokens.iter().map(|token| &token["status"]).collect();
    // Newest first: the expired one was made a day earlier.
    assert_eq!(statuses, [&json!("revoked"), &json!("expired")]);
    // Requests a dead token could not make are not its uses.
    assert!(tokens.iter().all(|token| token["uses"] == 0));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_token_reads_only_its_owners_data(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let alex_main = alex.checking("Alex main").await;
    let rui_main = rui.checking("Rui main").await;
    let rui_rent = rui.write(&rui_main, "Rent").await;
    let created = alex.token("Support", None).await;
    let secret = secret(&created);
    let alex_token = created["token"]["id"].as_str().unwrap().to_owned();

    let accounts = with_token(&app, &secret, Method::GET, "/api/accounts", None).await;
    let text = accounts.body.to_string();
    assert!(
        text.contains(&alex_main) && !text.contains(&rui_main),
        "{text}"
    );
    let transactions = with_token(&app, &secret, Method::GET, "/api/transactions", None).await;
    assert!(!transactions.body.to_string().contains("Rent"));
    let history = format!("/api/transactions/{rui_rent}/history");
    let answer = with_token(&app, &secret, Method::GET, &history, None).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND, "{}", answer.body);

    // Rui neither sees nor revokes Alex's token, nor reads its uses.
    assert!(rui.tokens().await.is_empty());
    let answer = rui
        .send(
            Method::DELETE,
            &format!("/api/me/tokens/{alex_token}"),
            None,
        )
        .await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    let answer = rui
        .send(
            Method::GET,
            &format!("/api/me/tokens/{alex_token}/uses"),
            None,
        )
        .await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    assert_eq!(alex.tokens().await[0]["status"], "active");
}

#[sqlx::test(migrations = "../../migrations")]
async fn each_use_is_recorded_without_its_query_string(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let created = alex.token("Support", None).await;
    let secret = secret(&created);
    let id = created["token"]["id"].as_str().unwrap();

    with_token(&app, &secret, Method::GET, "/api/accounts", None).await;
    with_token(
        &app,
        &secret,
        Method::GET,
        "/api/month?today=2026-10-15",
        None,
    )
    .await;

    let token = &alex.tokens().await[0];
    assert_eq!(token["uses"], 2);
    assert_eq!(token["last_use"]["method"], "GET");
    assert_eq!(token["last_use"]["path"], "/api/month");
    assert_eq!(token["last_use"]["refused"], false);
    let uses = alex
        .does(Method::GET, &format!("/api/me/tokens/{id}/uses"), None)
        .await;
    let paths: Vec<&Value> = uses
        .as_array()
        .unwrap()
        .iter()
        .map(|used| &used["path"])
        .collect();
    assert_eq!(paths, [&json!("/api/month"), &json!("/api/accounts")]);
    // Signing in with the session is not a use of the token.
    alex.does(Method::GET, "/api/accounts", None).await;
    assert_eq!(alex.tokens().await[0]["uses"], 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_token_is_kept_only_as_a_hash_and_shown_once(pool: PgPool) {
    let app = server(pool.clone());
    let (alex, _) = two_users(&app).await;
    let created = alex.token("Support", None).await;
    let secret = secret(&created);

    let kept: Vec<Vec<u8>> = sqlx::query_scalar("SELECT token_hash FROM access_tokens")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].len(), 32);
    assert!(
        !kept[0]
            .windows(16)
            .any(|part| secret.as_bytes().windows(16).any(|s| s == part))
    );
    let listed = alex.does(Method::GET, "/api/me/tokens", None).await;
    assert!(!listed.to_string().contains(&secret));
    assert!(listed[0].get("secret").is_none());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_token_lasts_30_days_by_default_and_90_at_most(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let days = |token: &Value| {
        let at = |field: &str| {
            chrono::DateTime::parse_from_rfc3339(token[field].as_str().unwrap()).unwrap()
        };
        (at("expires_at") - at("created_at")).num_days()
    };
    assert_eq!(days(&alex.token("Default", None).await["token"]), 30);
    assert_eq!(days(&alex.token("Longest", Some(90)).await["token"]), 90);

    for (body, code) in [
        (
            json!({ "name": "Too long", "days": 91 }),
            "token_days_invalid",
        ),
        (json!({ "name": "None", "days": 0 }), "token_days_invalid"),
        (json!({ "name": "  " }), "token_name_missing"),
        (json!({ "name": "x".repeat(61) }), "token_name_too_long"),
    ] {
        let answer = alex.send(Method::POST, "/api/me/tokens", Some(body)).await;
        assert_eq!(answer.status, StatusCode::BAD_REQUEST);
        assert_error(&answer.body, code);
    }
    assert_eq!(alex.tokens().await.len(), 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_token_works_only_as_a_bearer_and_not_without_a_session_to_make_it(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let secret = secret(&alex.token("Support", None).await);

    let cookie = format!("rahvo_session={secret}");
    let answer = call(&app, Method::GET, "/api/accounts", Some(&cookie), None).await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
    let answer = with_token(&app, "rahvo_pat_not-a-token", Method::GET, "/api/me", None).await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
    let answer = call(
        &app,
        Method::POST,
        "/api/me/tokens",
        None,
        Some(json!({ "name": "Anyone" })),
    )
    .await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
}
