//! Signing in with a provider, against Postgres (see `db.rs` for
//! `DATABASE_URL`) and pretend providers on this machine.

mod common;
#[allow(dead_code)]
#[path = "../examples/preview_provider.rs"]
mod preview_provider;

use std::collections::HashMap;

use axum::{
    Form, Json, Router,
    http::{HeaderMap, Method, StatusCode},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use common::{Answer, assert_error, call, call_with};
use preview_provider::{CLIENT_ID, CLIENT_SECRET};
use rahvo_api::{
    AppState, app,
    auth::oauth::{Kind, ProviderConfig, Providers, Secret},
    config::SignUp,
    mail::Mailer,
};
use serde_json::{Value, json};
use sqlx::PgPool;

const CODE: &str = "K7QM-4TPA";
const PASSWORD: &str = "a long admin passphrase";

/// Serves `router` on a free port of this machine; returns its address.
async fn serve(router: impl FnOnce(String) -> Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let router = router(address.clone());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    address
}

/// A pretend GitHub. The code is the JSON it answers: `{"user", "emails"}`.
fn github(_: String) -> Router {
    fn told(headers: &HeaderMap) -> Value {
        assert!(headers.contains_key("user-agent"), "GitHub refuses that");
        let value = headers["authorization"].to_str().unwrap();
        let json = URL_SAFE_NO_PAD
            .decode(value.strip_prefix("Bearer ").unwrap())
            .unwrap();
        serde_json::from_slice(&json).unwrap()
    }
    Router::new()
        .route(
            "/login/oauth/access_token",
            post(|Form(form): Form<HashMap<String, String>>| async move {
                // GitHub answers 200 also when it refuses.
                Json(if form["client_secret"] == CLIENT_SECRET {
                    json!({ "access_token": form["code"], "token_type": "bearer" })
                } else {
                    json!({ "error": "incorrect_client_credentials" })
                })
            }),
        )
        .route(
            "/user",
            get(|headers: HeaderMap| async move { Json(told(&headers)["user"].clone()) }),
        )
        .route(
            "/user/emails",
            get(|headers: HeaderMap| async move { Json(told(&headers)["emails"].clone()) }),
        )
}

fn provider(id: &'static str, name: &str, kind: Kind) -> ProviderConfig {
    ProviderConfig {
        id,
        name: name.to_owned(),
        client_id: CLIENT_ID.to_owned(),
        client_secret: Secret(CLIENT_SECRET.to_owned()),
        kind,
    }
}

/// A server with both pretend providers.
async fn server(pool: PgPool, sign_up: SignUp) -> Router {
    server_and_mail(pool, sign_up).await.0
}

/// [`server`], and with sign-up open what it sent: it needs email then.
async fn server_and_mail(pool: PgPool, sign_up: SignUp) -> (Router, Mailer) {
    let issuer = serve(preview_provider::router).await;
    let site = serve(github).await;
    let providers = vec![
        provider(
            "github",
            "GitHub",
            Kind::GitHub {
                site: site.clone(),
                api: site,
            },
        ),
        provider("oidc", "Home", Kind::Oidc { issuer }),
    ];
    let mailer = Mailer::memory();
    let state = AppState::new(pool)
        .with_sign_up(sign_up)
        .with_mail((sign_up == SignUp::Open).then(|| mailer.clone()))
        .with_providers(Providers::new(providers, None));
    state.setup.set(CODE);
    (app(state), mailer)
}

/// [`server`], with Alex as its admin.
async fn server_with_alex(pool: PgPool) -> Router {
    let app = server(pool, SignUp::Closed).await;
    admin(&app).await;
    app
}

/// Creates Alex, the admin; returns the session cookie.
async fn admin(app: &Router) -> String {
    let body = json!({
        "code": CODE,
        "name": "Alex Doe",
        "email": "alex@example.com",
        "password": PASSWORD,
    });
    let answer = call(app, Method::POST, "/api/setup", None, Some(body)).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    answer.session_cookie()
}

/// A trip to a provider that has begun.
struct Trip {
    provider: &'static str,
    cookie: String,
    /// The address the browser is sent to, and what it carries.
    url: String,
    query: HashMap<String, String>,
}

impl Trip {
    async fn start(app: &Router, provider: &'static str) -> Self {
        let path = format!("/api/oauth/{provider}/start");
        let answer = call_with(
            app,
            Method::GET,
            &path,
            &[
                ("host", "rahvo.example.com"),
                ("x-forwarded-proto", "https"),
            ],
            None,
        )
        .await;
        assert_eq!(answer.status, StatusCode::SEE_OTHER);
        let location = location(&answer);
        let (url, query) = location.split_once('?').unwrap();
        Self {
            provider,
            cookie: answer.session_cookie(),
            url: url.to_owned(),
            query: form_urlencoded::parse(query.as_bytes())
                .into_owned()
                .collect(),
        }
    }

    /// The provider sends the browser back with `query`, with these cookies.
    async fn back(&self, app: &Router, query: &[(&str, &str)], cookie: Option<&str>) -> Answer {
        let query = form_urlencoded::Serializer::new(String::new())
            .extend_pairs(query)
            .finish();
        let path = format!("/api/oauth/{}/callback?{query}", self.provider);
        let mut headers = vec![
            ("host", "rahvo.example.com"),
            ("x-forwarded-proto", "https"),
        ];
        if let Some(cookie) = cookie {
            headers.push(("cookie", cookie));
        }
        call_with(app, Method::GET, &path, &headers, None).await
    }

    /// … with the code that stands for `who`.
    async fn back_as(&self, app: &Router, who: &Value) -> Answer {
        let code = if self.provider == "github" {
            who.clone()
        } else {
            let mut claims = who.clone();
            if claims.get("nonce").is_none() {
                claims["nonce"] = json!(self.query["nonce"]);
            }
            json!({ "challenge": self.query["code_challenge"], "claims": claims })
        };
        let code = URL_SAFE_NO_PAD.encode(code.to_string());
        let state = self.query["state"].as_str();
        let query = [("code", code.as_str()), ("state", state)];
        self.back(app, &query, Some(&self.cookie)).await
    }
}

async fn sign_in(app: &Router, provider: &'static str, who: &Value) -> Answer {
    Trip::start(app, provider).await.back_as(app, who).await
}

fn location(answer: &Answer) -> String {
    answer.headers["location"].to_str().unwrap().to_owned()
}

/// The person is in: the app's page, a session, and no leftover cookie.
async fn assert_signed_in(app: &Router, answer: &Answer) -> Value {
    assert_eq!(answer.status, StatusCode::SEE_OTHER);
    assert_eq!(location(answer), "/");
    let cookies: Vec<&str> = answer
        .headers
        .get_all("set-cookie")
        .iter()
        .map(|value| value.to_str().unwrap())
        .collect();
    assert_eq!(cookies.len(), 2, "{cookies:?}");
    assert!(cookies[0].starts_with("rahvo_session="), "{cookies:?}");
    assert!(
        cookies[1].starts_with("rahvo_oauth=; Max-Age=0"),
        "{cookies:?}"
    );
    let me = call(
        app,
        Method::GET,
        "/api/me",
        Some(&answer.session_cookie()),
        None,
    )
    .await;
    assert_eq!(me.status, StatusCode::OK, "{}", me.body);
    me.body
}

/// The person is back at the sign-in screen, without a session.
fn assert_refused(answer: &Answer, code: &str, provider: &str) {
    assert_eq!(answer.status, StatusCode::SEE_OTHER);
    assert_eq!(
        location(answer),
        format!("/sign-in?error={code}&provider={provider}")
    );
    for cookie in answer.headers.get_all("set-cookie") {
        let cookie = cookie.to_str().unwrap();
        assert!(!cookie.starts_with("rahvo_session="), "{cookie}");
    }
}

/// How many users, and how many provider accounts are linked to one.
async fn counts(pool: &PgPool) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM users),
                (SELECT count(*) FROM identities WHERE provider <> 'password')",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

fn alex() -> Value {
    json!({ "sub": "alex-1", "email": "Alex@Example.com", "email_verified": true })
}

fn github_alex() -> Value {
    json!({
        "user": { "id": 42, "login": "alexdoe", "email": null },
        "emails": [
            { "email": "other@example.com", "verified": true, "primary": true },
            { "email": "alex@example.com", "verified": true, "primary": false },
        ],
    })
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_sign_in_screen_learns_the_providers(pool: PgPool) {
    let app = server(pool.clone(), SignUp::Closed).await;
    let status = call(&app, Method::GET, "/api/setup", None, None).await;
    assert_eq!(
        status.body["providers"],
        json!([{ "id": "github", "name": "GitHub" }, { "id": "oidc", "name": "Home" }])
    );

    // One that is not configured does not exist.
    let answer = call(&app, Method::GET, "/api/oauth/google/start", None, None).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    assert_error(&answer.body, "not_found");
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_browser_leaves_with_a_state_and_a_challenge(pool: PgPool) {
    let app = server(pool, SignUp::Closed).await;
    let trip = Trip::start(&app, "oidc").await;
    assert_eq!(trip.url, "/preview-provider.html");
    assert_eq!(
        trip.query["redirect_uri"],
        "https://rahvo.example.com/api/oauth/oidc/callback"
    );
    assert_eq!(trip.query["response_type"], "code");
    assert_eq!(trip.query["client_id"], CLIENT_ID);
    assert_eq!(trip.query["scope"], "openid email");
    assert_eq!(trip.query["code_challenge_method"], "S256");
    // The secret itself stays in the cookie.
    let secret = trip.cookie.strip_prefix("rahvo_oauth=").unwrap();
    assert!(secret.len() >= 40);
    assert!(trip.query.values().all(|value| !value.contains(secret)));

    let trip = Trip::start(&app, "github").await;
    assert!(trip.url.ends_with("/login/oauth/authorize"), "{}", trip.url);
    assert_eq!(trip.query["scope"], "user:email");
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_same_email_opens_the_account_that_exists(pool: PgPool) {
    let app = server_with_alex(pool.clone()).await;
    let me = assert_signed_in(&app, &sign_in(&app, "oidc", &alex()).await).await;
    assert_eq!(me["email"], "alex@example.com");
    assert_eq!(me["is_admin"], true);
    assert_eq!(me["signed_in_with"], "Home");
    assert_eq!(counts(&pool).await, (1, 1));

    // Again, now with another email there: the link is by the person's id.
    let moved = json!({ "sub": "alex-1", "email": "new@example.com", "email_verified": false });
    let me = assert_signed_in(&app, &sign_in(&app, "oidc", &moved).await).await;
    assert_eq!(me["email"], "alex@example.com");
    assert_eq!(counts(&pool).await, (1, 1));

    // The password still works, and that session says so.
    let body = json!({ "email": "alex@example.com", "password": PASSWORD });
    let answer = call(&app, Method::POST, "/api/session", None, Some(body)).await;
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.body["signed_in_with"], Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn github_opens_the_account_with_any_confirmed_email(pool: PgPool) {
    let app = server_with_alex(pool.clone()).await;
    let me = assert_signed_in(&app, &sign_in(&app, "github", &github_alex()).await).await;
    assert_eq!(me["email"], "alex@example.com");
    assert_eq!(me["signed_in_with"], "GitHub");

    // Both providers may open the same account.
    assert_signed_in(&app, &sign_in(&app, "oidc", &alex()).await).await;
    assert_eq!(counts(&pool).await, (1, 2));
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_unconfirmed_email_opens_nothing(pool: PgPool) {
    let app = server_with_alex(pool.clone()).await;
    for who in [
        json!({ "sub": "eve", "email": "alex@example.com", "email_verified": false }),
        json!({ "sub": "eve", "email": "alex@example.com" }),
        json!({ "sub": "eve" }),
    ] {
        let answer = sign_in(&app, "oidc", &who).await;
        assert_refused(&answer, "oauth_email_unconfirmed", "oidc");
    }
    let mut who = github_alex();
    who["emails"][1]["verified"] = json!(false);
    let answer = sign_in(&app, "github", &who).await;
    assert_refused(&answer, "oauth_no_account", "github");
    assert_eq!(counts(&pool).await, (1, 0));
}

/// The operator's rule (issue #19): a provider never opens a new account.
#[sqlx::test(migrations = "../../migrations")]
async fn a_provider_never_creates_an_account(pool: PgPool) {
    let who = json!({ "sub": "mia", "email": "mia@example.com", "email_verified": true });
    let app = server(pool.clone(), SignUp::Open).await;
    let answer = sign_in(&app, "oidc", &who).await;
    assert_refused(&answer, "oauth_no_account", "oidc");
    assert_eq!(counts(&pool).await, (0, 0));

    // Nor with sign-up open and an admin (who confirmed their email).
    let cookie = admin(&app).await;
    sqlx::query("UPDATE users SET email_confirmed_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    let answer = sign_in(&app, "oidc", &who).await;
    assert_refused(&answer, "oauth_no_account", "oidc");
    assert_eq!(counts(&pool).await, (1, 0));

    // Once the admin adds the person, it opens their account.
    let body = json!({ "name": "Mia", "email": "mia@example.com", "password": PASSWORD });
    let added = call(&app, Method::POST, "/api/users", Some(&cookie), Some(body)).await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.body);
    let me = assert_signed_in(&app, &sign_in(&app, "oidc", &who).await).await;
    assert_eq!(me["id"], added.body["id"]);
    assert_eq!(counts(&pool).await, (2, 1));
}

/// Somebody who signs up may type any email. Its owner must not end up in that
/// account, whose password somebody else knows.
#[sqlx::test(migrations = "../../migrations")]
async fn an_account_made_by_signing_up_is_not_linked_by_its_email(pool: PgPool) {
    let app = server(pool.clone(), SignUp::Open).await;
    admin(&app).await;
    let body = json!({ "name": "Mia?", "email": "mia@example.com", "password": PASSWORD });
    let answer = call(&app, Method::POST, "/api/sign-up", None, Some(body)).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);

    let who = json!({ "sub": "mia", "email": "mia@example.com", "email_verified": true });
    let answer = sign_in(&app, "oidc", &who).await;
    assert_refused(&answer, "oauth_account_unconfirmed", "oidc");
    assert_eq!(counts(&pool).await, (2, 0));
}

/// Once the person who signed up types the code sent to the email, it is
/// theirs: a provider that confirms it opens the account (issue #98).
#[sqlx::test(migrations = "../../migrations")]
async fn an_account_made_by_signing_up_is_linked_once_its_email_is_confirmed(pool: PgPool) {
    let (app, mailer) = server_and_mail(pool.clone(), SignUp::Open).await;
    admin(&app).await;
    let body = json!({ "name": "Mia", "email": "mia@example.com", "password": PASSWORD });
    let answer = call(&app, Method::POST, "/api/sign-up", None, Some(body)).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    let cookie = answer.session_cookie();
    let code = common::code_sent_to(&mailer, "mia@example.com");
    let body = json!({ "code": code });
    let answer = call(
        &app,
        Method::POST,
        "/api/me/email/confirm",
        Some(&cookie),
        Some(body),
    )
    .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);

    let who = json!({ "sub": "mia", "email": "mia@example.com", "email_verified": true });
    let me = assert_signed_in(&app, &sign_in(&app, "oidc", &who).await).await;
    assert_eq!(me["id"], answer.body["id"]);
    assert_eq!(counts(&pool).await, (2, 1));
}

/// An account whose email whoever runs the server gave, asked to confirm it:
/// signing in with a provider that confirms the same email is enough.
#[sqlx::test(migrations = "../../migrations")]
async fn a_provider_that_confirms_the_email_confirms_it_for_rahvo(pool: PgPool) {
    let (app, _) = server_and_mail(pool.clone(), SignUp::Open).await;
    admin(&app).await;
    let me = assert_signed_in(&app, &sign_in(&app, "oidc", &alex()).await).await;
    assert_eq!(me["email_confirmation"], Value::Null);
    let confirmed: bool = sqlx::query_scalar("SELECT email_confirmed_at IS NOT NULL FROM users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(confirmed);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_account_takes_one_account_of_each_provider(pool: PgPool) {
    let app = server_with_alex(pool.clone()).await;
    assert_signed_in(&app, &sign_in(&app, "oidc", &alex()).await).await;
    let mut other = alex();
    other["sub"] = json!("alex-2");
    let answer = sign_in(&app, "oidc", &other).await;
    assert_refused(&answer, "oauth_other_linked", "oidc");
    assert_eq!(counts(&pool).await, (1, 1));
}

/// The way back only counts in the browser that left, for the same provider.
#[sqlx::test(migrations = "../../migrations")]
async fn a_way_back_that_is_not_this_browsers_is_refused(pool: PgPool) {
    let app = server_with_alex(pool.clone()).await;
    let trip = Trip::start(&app, "oidc").await;
    let state = trip.query["state"].as_str();
    let code = URL_SAFE_NO_PAD.encode(
        json!({
            "challenge": trip.query["code_challenge"],
            "claims": {
                "sub": "alex-1",
                "email": "alex@example.com",
                "email_verified": true,
                "nonce": trip.query["nonce"],
            },
        })
        .to_string(),
    );
    let good = [("code", code.as_str()), ("state", state)];
    let cookie = Some(trip.cookie.as_str());
    for (query, cookie) in [
        (&good[..], None),
        (&good[..], Some("rahvo_oauth=made-up")),
        (&good[..1], cookie),
        (&[("code", code.as_str()), ("state", "made-up")][..], cookie),
    ] {
        let answer = trip.back(&app, query, cookie).await;
        assert_refused(&answer, "oauth_expired", "oidc");
    }
    // This browser's, but begun at another provider.
    let elsewhere = Trip {
        provider: "github",
        ..trip
    };
    let state = elsewhere.query["state"].as_str();
    let good = [("code", code.as_str()), ("state", state)];
    let answer = elsewhere.back(&app, &good, Some(&elsewhere.cookie)).await;
    assert_refused(&answer, "oauth_expired", "github");
    assert_eq!(counts(&pool).await, (1, 0));

    // And the same code in the right browser is good.
    let answer = Trip {
        provider: "oidc",
        ..elsewhere
    }
    .back_as(&app, &alex())
    .await;
    assert_signed_in(&app, &answer).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn saying_no_at_the_provider_is_not_a_failure(pool: PgPool) {
    let app = server_with_alex(pool).await;
    let trip = Trip::start(&app, "oidc").await;
    for (error, code) in [
        ("access_denied", "oauth_cancelled"),
        ("server_error", "oauth_failed"),
    ] {
        let query = [("error", error), ("state", trip.query["state"].as_str())];
        let answer = trip.back(&app, &query, Some(&trip.cookie)).await;
        assert_refused(&answer, code, "oidc");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_token_that_is_not_for_this_try_opens_nothing(pool: PgPool) {
    let app = server_with_alex(pool.clone()).await;
    for (claim, value) in [
        ("nonce", json!("another")),
        ("aud", json!("another-app")),
        ("iss", json!("https://evil.example.com")),
        ("exp", json!(1)),
    ] {
        let mut who = alex();
        who[claim] = value;
        let answer = sign_in(&app, "oidc", &who).await;
        assert_refused(&answer, "oauth_failed", "oidc");
    }
    assert_eq!(counts(&pool).await, (1, 0));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_provider_that_does_not_answer_leads_back(pool: PgPool) {
    let issuer = "http://127.0.0.1:1".to_owned();
    let down = provider("oidc", "Home", Kind::Oidc { issuer });
    let providers = Providers::new(vec![down], Some("https://rahvo.example.com/".to_owned()));
    let app = app(AppState::new(pool).with_providers(providers));
    let answer = call(&app, Method::GET, "/api/oauth/oidc/start", None, None).await;
    assert_refused(&answer, "oauth_failed", "oidc");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_new_name_keeps_how_the_session_was_opened(pool: PgPool) {
    let app = server_with_alex(pool).await;
    let cookie = sign_in(&app, "oidc", &alex()).await.session_cookie();
    let body = json!({ "name": "Alex Lund" });
    let answer = call(&app, Method::PATCH, "/api/me", Some(&cookie), Some(body)).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(answer.body["name"], "Alex Lund");
    assert_eq!(answer.body["signed_in_with"], "Home");
}
