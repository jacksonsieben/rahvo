//! Accounts, signing in and sessions, against Postgres (see `db.rs` for
//! `DATABASE_URL`).

mod common;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use common::{Answer, assert_error, call, call_with, code_sent_to};
use rahvo_api::{AppState, app, config::SignUp, mail::Mailer};
use serde_json::{Value, json};
use sqlx::PgPool;

const CODE: &str = "K7QM-4TPA";
const ADMIN_PASSWORD: &str = "a long admin passphrase";
const USER_PASSWORD: &str = "another long passphrase";

/// The router with a known setup code, as if the server had just printed it.
fn server(pool: PgPool) -> Router {
    let state = AppState::new(pool);
    state.setup.set(CODE);
    app(state)
}

fn first_account() -> Value {
    json!({
        "code": "k7qm 4tpa",
        "name": "  Alex Doe ",
        "email": "Alex@Example.com",
        "password": ADMIN_PASSWORD,
    })
}

/// Creates the admin and returns its session cookie.
async fn admin(app: &Router) -> String {
    let answer = call(app, Method::POST, "/api/setup", None, Some(first_account())).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    answer.session_cookie()
}

async fn sign_in(app: &Router, email: &str, password: &str) -> Answer {
    call(
        app,
        Method::POST,
        "/api/session",
        None,
        Some(json!({ "email": email, "password": password })),
    )
    .await
}

/// The admin adds a user, who signs in; returns the user's id and cookie.
async fn second_user(app: &Router, admin: &str) -> (String, String) {
    let added = call(
        app,
        Method::POST,
        "/api/users",
        Some(admin),
        Some(json!({ "name": "Rui", "email": "rui@example.com", "password": USER_PASSWORD })),
    )
    .await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.body);
    let answer = sign_in(app, "rui@example.com", USER_PASSWORD).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    (
        added.body["id"].as_str().unwrap().to_owned(),
        answer.session_cookie(),
    )
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_empty_server_needs_setup_and_then_does_not(pool: PgPool) {
    let app = server(pool);
    let answer = call(&app, Method::GET, "/api/setup", None, None).await;
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(
        answer.body,
        json!({ "needed": true, "sign_up_open": false, "providers": [] })
    );

    admin(&app).await;
    let answer = call(&app, Method::GET, "/api/setup", None, None).await;
    assert_eq!(
        answer.body,
        json!({ "needed": false, "sign_up_open": false, "providers": [] })
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_first_account_is_the_admin_and_is_signed_in(pool: PgPool) {
    let app = server(pool);
    let answer = call(
        &app,
        Method::POST,
        "/api/setup",
        None,
        Some(first_account()),
    )
    .await;
    assert_eq!(answer.status, StatusCode::CREATED);
    assert_eq!(answer.body["name"], "Alex Doe");
    assert_eq!(answer.body["email"], "alex@example.com");
    assert_eq!(answer.body["initials"], "AD");
    assert_eq!(answer.body["is_admin"], true);

    let set_cookie = answer.headers["set-cookie"].to_str().unwrap();
    assert!(set_cookie.starts_with("rahvo_session="), "{set_cookie}");
    assert!(set_cookie.contains("HttpOnly"), "{set_cookie}");
    assert!(set_cookie.contains("SameSite=Lax"), "{set_cookie}");

    let me = call(
        &app,
        Method::GET,
        "/api/me",
        Some(&answer.session_cookie()),
        None,
    )
    .await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body, answer.body);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_first_account_needs_the_setup_code(pool: PgPool) {
    let app = server(pool.clone());
    let mut wrong = first_account();
    wrong["code"] = json!("K7QM-4TPB");
    let answer = call(&app, Method::POST, "/api/setup", None, Some(wrong)).await;
    assert_eq!(answer.status, StatusCode::FORBIDDEN);
    assert_error(&answer.body, "setup_code_wrong");

    // A server that printed no code takes none.
    let no_code = app_without_code(pool);
    let answer = call(
        &no_code,
        Method::POST,
        "/api/setup",
        None,
        Some(first_account()),
    )
    .await;
    assert_eq!(answer.status, StatusCode::FORBIDDEN);
    assert_error(&answer.body, "setup_code_wrong");
}

fn app_without_code(pool: PgPool) -> Router {
    app(AppState::new(pool))
}

#[sqlx::test(migrations = "../../migrations")]
async fn no_account_can_be_created_from_outside_once_one_exists(pool: PgPool) {
    let app = server(pool.clone());
    admin(&app).await;

    // The same code again, even on a new run that still had it.
    let answer = call(
        &app,
        Method::POST,
        "/api/setup",
        None,
        Some(first_account()),
    )
    .await;
    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_error(&answer.body, "setup_done");
    let restarted = server(pool.clone());
    let mut other = first_account();
    other["email"] = json!("eve@example.com");
    let answer = call(&restarted, Method::POST, "/api/setup", None, Some(other)).await;
    assert_eq!(answer.status, StatusCode::CONFLICT);

    let users: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(users, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_server_prints_a_code_only_while_it_has_no_user(pool: PgPool) {
    let state = AppState::new(pool.clone());
    let code = rahvo_api::auth::setup::prepare(&state.pool, &state.setup)
        .await
        .unwrap()
        .expect("a code on an empty server");
    let app = app(state);
    let mut body = first_account();
    body["code"] = json!(code);
    let answer = call(&app, Method::POST, "/api/setup", None, Some(body)).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);

    let state = AppState::new(pool);
    let code = rahvo_api::auth::setup::prepare(&state.pool, &state.setup)
        .await
        .unwrap();
    assert_eq!(code, None);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_new_account_needs_a_valid_email_name_and_password(pool: PgPool) {
    let app = server(pool);
    for (field, value, code) in [
        ("password", "too short!", "password_too_short"),
        ("email", "alex.example.com", "email_invalid"),
        ("name", "   ", "name_missing"),
    ] {
        let mut body = first_account();
        body[field] = json!(value);
        let answer = call(&app, Method::POST, "/api/setup", None, Some(body)).await;
        assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{field}");
        assert_error(&answer.body, code);
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn signing_in_takes_the_email_in_any_case(pool: PgPool) {
    let app = server(pool);
    admin(&app).await;
    let answer = sign_in(&app, " ALEX@example.COM", ADMIN_PASSWORD).await;
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.body["email"], "alex@example.com");
    let me = call(
        &app,
        Method::GET,
        "/api/me",
        Some(&answer.session_cookie()),
        None,
    )
    .await;
    assert_eq!(me.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_wrong_email_and_a_wrong_password_get_the_same_answer(pool: PgPool) {
    let app = server(pool);
    admin(&app).await;
    let wrong_password = sign_in(&app, "alex@example.com", "not the passphrase").await;
    let wrong_email = sign_in(&app, "nobody@example.com", ADMIN_PASSWORD).await;
    let not_an_email = sign_in(&app, "nobody", ADMIN_PASSWORD).await;
    for answer in [&wrong_password, &wrong_email, &not_an_email] {
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
        assert_error(&answer.body, "sign_in_failed");
        assert!(answer.headers.get("set-cookie").is_none());
    }
    assert_eq!(wrong_password.body, wrong_email.body);
}

#[sqlx::test(migrations = "../../migrations")]
async fn repeated_failures_make_the_next_try_wait(pool: PgPool) {
    let app = server(pool);
    admin(&app).await;
    for _ in 0..5 {
        let answer = sign_in(&app, "alex@example.com", "not the passphrase").await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
    }
    // Even the right password waits now.
    let answer = sign_in(&app, "alex@example.com", ADMIN_PASSWORD).await;
    assert_eq!(answer.status, StatusCode::TOO_MANY_REQUESTS);
    assert_error(&answer.body, "too_many_attempts");
    assert_eq!(answer.headers["retry-after"], "1");
    // Another email does not.
    let answer = sign_in(&app, "rui@example.com", ADMIN_PASSWORD).await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "../../migrations")]
async fn without_a_live_session_private_routes_answer_401(pool: PgPool) {
    let app = server(pool.clone());
    let cookie = admin(&app).await;
    sqlx::query("UPDATE sessions SET expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();
    for cookie in [
        None,
        Some("rahvo_session=made-up"),
        Some(cookie.as_str()), // expired
    ] {
        for (method, path) in [
            (Method::GET, "/api/me"),
            (Method::PATCH, "/api/me"),
            (Method::PUT, "/api/me/password"),
            (Method::DELETE, "/api/session"),
            (Method::POST, "/api/users"),
            (Method::POST, "/api/me/email/code"),
            (Method::POST, "/api/me/email/confirm"),
            (Method::PUT, "/api/me/email"),
        ] {
            let answer = call(&app, method.clone(), path, cookie, Some(json!({}))).await;
            assert_eq!(
                answer.status,
                StatusCode::UNAUTHORIZED,
                "{method} {path} {cookie:?}"
            );
            assert_error(&answer.body, "unauthorized");
        }
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn signing_out_ends_this_session_only(pool: PgPool) {
    let app = server(pool);
    let first_device = admin(&app).await;
    let second_device = sign_in(&app, "alex@example.com", ADMIN_PASSWORD)
        .await
        .session_cookie();

    let answer = call(
        &app,
        Method::DELETE,
        "/api/session",
        Some(&first_device),
        None,
    )
    .await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);
    let cleared = answer.headers["set-cookie"].to_str().unwrap();
    assert!(cleared.starts_with("rahvo_session=;"), "{cleared}");
    assert!(cleared.contains("Max-Age=0"), "{cleared}");

    let me = call(&app, Method::GET, "/api/me", Some(&first_device), None).await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
    let me = call(&app, Method::GET, "/api/me", Some(&second_device), None).await;
    assert_eq!(me.status, StatusCode::OK);
}

/// Rahvo's apps ask for the token in a header, not a cookie, and send it back
/// as `Authorization: Bearer`; a web page signing in never sees one.
#[sqlx::test(migrations = "../../migrations")]
async fn the_apps_sign_in_with_a_bearer_token(pool: PgPool) {
    let app = server(pool);
    admin(&app).await;
    let credentials = json!({ "email": "alex@example.com", "password": ADMIN_PASSWORD });

    let answer = call_with(
        &app,
        Method::POST,
        "/api/session",
        &[("origin", "tauri://localhost"), ("rahvo-client", "app")],
        Some(credentials.clone()),
    )
    .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert!(!answer.headers.contains_key("set-cookie"));
    let token = answer.headers["rahvo-session"].to_str().unwrap().to_owned();
    assert!(token.len() >= 40, "{token}");
    let bearer = format!("Bearer {token}");

    let me = call_with(
        &app,
        Method::GET,
        "/api/me",
        &[("authorization", &bearer)],
        None,
    )
    .await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["email"], "alex@example.com");

    let out = call_with(
        &app,
        Method::DELETE,
        "/api/session",
        &[("authorization", &bearer)],
        None,
    )
    .await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);
    let me = call_with(
        &app,
        Method::GET,
        "/api/me",
        &[("authorization", &bearer)],
        None,
    )
    .await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);

    // The web app, even on an app's origin, gets the cookie and no token.
    for headers in [&[("origin", "tauri://localhost")][..], &[]] {
        let answer = call_with(
            &app,
            Method::POST,
            "/api/session",
            headers,
            Some(credentials.clone()),
        )
        .await;
        assert_eq!(answer.status, StatusCode::OK);
        assert!(answer.headers.contains_key("set-cookie"));
        assert!(!answer.headers.contains_key("rahvo-session"));
    }
}

/// Each user reads only their own data, and one signing out leaves the other
/// signed in.
#[sqlx::test(migrations = "../../migrations")]
async fn a_user_never_reads_another_users_data(pool: PgPool) {
    let app = server(pool);
    let alex = admin(&app).await;
    let (rui_id, rui) = second_user(&app, &alex).await;

    let me = call(&app, Method::GET, "/api/me", Some(&rui), None).await;
    assert_eq!(me.body["id"], rui_id.as_str());
    assert_eq!(me.body["email"], "rui@example.com");
    assert_eq!(me.body["is_admin"], false);
    let me = call(&app, Method::GET, "/api/me", Some(&alex), None).await;
    assert_eq!(me.body["email"], "alex@example.com");
    assert_ne!(me.body["id"], rui_id.as_str());

    // Sending both cookies does not mix them: the first one is used.
    let both = format!("{rui}; {alex}");
    let me = call(&app, Method::GET, "/api/me", Some(&both), None).await;
    assert_eq!(me.body["id"], rui_id.as_str());

    let out = call(&app, Method::DELETE, "/api/session", Some(&rui), None).await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);
    let me = call(&app, Method::GET, "/api/me", Some(&alex), None).await;
    assert_eq!(me.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_the_admin_adds_people(pool: PgPool) {
    let app = server(pool);
    let alex = admin(&app).await;
    let (_, rui) = second_user(&app, &alex).await;
    let answer = call(
        &app,
        Method::POST,
        "/api/users",
        Some(&rui),
        Some(json!({ "name": "Eve", "email": "eve@example.com", "password": USER_PASSWORD })),
    )
    .await;
    assert_eq!(answer.status, StatusCode::FORBIDDEN);
    assert_error(&answer.body, "forbidden");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_email_belongs_to_one_user(pool: PgPool) {
    let app = server(pool);
    let alex = admin(&app).await;
    let answer = call(
        &app,
        Method::POST,
        "/api/users",
        Some(&alex),
        Some(json!({ "name": "Other", "email": "ALEX@example.com", "password": USER_PASSWORD })),
    )
    .await;
    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_error(&answer.body, "email_taken");
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_database_keeps_no_password_or_token_in_clear(pool: PgPool) {
    let app = server(pool.clone());
    let cookie = admin(&app).await;
    let hash: String = sqlx::query_scalar("SELECT secret_hash FROM identities")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(hash.starts_with("$argon2id$"), "{hash}");
    assert!(!hash.contains(ADMIN_PASSWORD));

    let token = cookie.trim_start_matches("rahvo_session=");
    let stored: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM sessions WHERE token_hash = convert_to($1, 'UTF8')",
    )
    .bind(token)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored, 0);
}

/// The router with sign-up open (`RAHVO_SIGN_UP=open`) and email, which it
/// needs.
fn open_server(pool: PgPool) -> Router {
    mail_server(pool).0
}

/// [`open_server`] and what it sent.
fn mail_server(pool: PgPool) -> (Router, Mailer) {
    let mailer = Mailer::memory_with_contact("Rahvo <support@rahvo.app>");
    let state = AppState::new(pool)
        .with_sign_up(SignUp::Open)
        .with_mail(Some(mailer.clone()));
    state.setup.set(CODE);
    (app(state), mailer)
}

fn newcomer() -> Value {
    json!({ "name": "Mia Lund", "email": "Mia@Example.com", "password": USER_PASSWORD })
}

async fn users(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn by_default_nobody_signs_up_on_their_own(pool: PgPool) {
    let app = server(pool.clone());
    admin(&app).await;
    let answer = call(&app, Method::POST, "/api/sign-up", None, Some(newcomer())).await;
    assert_eq!(answer.status, StatusCode::FORBIDDEN);
    assert_error(&answer.body, "sign_up_closed");
    assert_eq!(users(&pool).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn with_sign_up_open_anyone_creates_an_account_and_is_signed_in(pool: PgPool) {
    let app = open_server(pool.clone());
    admin(&app).await;
    let status = call(&app, Method::GET, "/api/setup", None, None).await;
    assert_eq!(
        status.body,
        json!({ "needed": false, "sign_up_open": true, "providers": [] })
    );

    let answer = call(&app, Method::POST, "/api/sign-up", None, Some(newcomer())).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    assert_eq!(answer.body["email"], "mia@example.com");
    assert_eq!(answer.body["is_admin"], false);
    assert_eq!(answer.body["email_confirmation"]["code_sent"], true);
    let me = call(
        &app,
        Method::GET,
        "/api/me",
        Some(&answer.session_cookie()),
        None,
    )
    .await;
    assert_eq!(me.body["id"], answer.body["id"]);
    assert_eq!(me.body["email_confirmation"]["code_sent"], true);

    let again = sign_in(&app, "mia@example.com", USER_PASSWORD).await;
    assert_eq!(again.status, StatusCode::OK);

    // An email belongs to one account, also through sign-up.
    let twice = call(&app, Method::POST, "/api/sign-up", None, Some(newcomer())).await;
    assert_eq!(twice.status, StatusCode::CONFLICT);
    assert_error(&twice.body, "email_taken");

    // And the same rules as any new account.
    let mut short = newcomer();
    short["email"] = json!("other@example.com");
    short["password"] = json!("short");
    let answer = call(&app, Method::POST, "/api/sign-up", None, Some(short)).await;
    assert_eq!(answer.status, StatusCode::BAD_REQUEST);
    assert_error(&answer.body, "password_too_short");
}

#[sqlx::test(migrations = "../../migrations")]
async fn sign_up_never_creates_the_first_account(pool: PgPool) {
    let app = open_server(pool.clone());
    let answer = call(&app, Method::POST, "/api/sign-up", None, Some(newcomer())).await;
    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_error(&answer.body, "setup_needed");
    assert_eq!(users(&pool).await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_person_changes_their_own_name_only(pool: PgPool) {
    let app = server(pool);
    let admin = admin(&app).await;
    let (_, rui) = second_user(&app, &admin).await;

    let answer = call(
        &app,
        Method::PATCH,
        "/api/me",
        Some(&rui),
        Some(json!({ "name": "  Rui Costa " })),
    )
    .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(answer.body["name"], "Rui Costa");
    assert_eq!(answer.body["initials"], "RC");
    assert_eq!(answer.body["email"], "rui@example.com");
    let me = call(&app, Method::GET, "/api/me", Some(&rui), None).await;
    assert_eq!(me.body, answer.body);
    let me = call(&app, Method::GET, "/api/me", Some(&admin), None).await;
    assert_eq!(me.body["name"], "Alex Doe");

    let answer = call(
        &app,
        Method::PATCH,
        "/api/me",
        Some(&rui),
        Some(json!({ "name": "  " })),
    )
    .await;
    assert_error(&answer.body, "name_missing");
}

async fn change_password(app: &Router, cookie: &str, current: &str, new: &str) -> Answer {
    call(
        app,
        Method::PUT,
        "/api/me/password",
        Some(cookie),
        Some(json!({ "current": current, "new": new })),
    )
    .await
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_new_password_replaces_the_old_and_signs_out_the_other_devices(pool: PgPool) {
    let app = server(pool);
    let here = admin(&app).await;
    let there = sign_in(&app, "alex@example.com", ADMIN_PASSWORD)
        .await
        .session_cookie();
    let (_, rui) = second_user(&app, &here).await;

    let new = "a brand new passphrase";
    let answer = change_password(&app, &here, ADMIN_PASSWORD, new).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT, "{}", answer.body);

    for (cookie, status) in [
        (&here, StatusCode::OK),
        (&there, StatusCode::UNAUTHORIZED),
        (&rui, StatusCode::OK),
    ] {
        let me = call(&app, Method::GET, "/api/me", Some(cookie), None).await;
        assert_eq!(me.status, status);
    }
    let old = sign_in(&app, "alex@example.com", ADMIN_PASSWORD).await;
    assert_eq!(old.status, StatusCode::UNAUTHORIZED);
    let signed_in = sign_in(&app, "alex@example.com", new).await;
    assert_eq!(signed_in.status, StatusCode::OK);
    let other = sign_in(&app, "rui@example.com", USER_PASSWORD).await;
    assert_eq!(other.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../../migrations")]
async fn changing_the_password_needs_the_current_one_and_a_good_new_one(pool: PgPool) {
    let app = server(pool);
    let cookie = admin(&app).await;

    let answer = change_password(&app, &cookie, ADMIN_PASSWORD, "short").await;
    assert_error(&answer.body, "password_too_short");
    for _ in 0..5 {
        let answer = change_password(&app, &cookie, "not my password", USER_PASSWORD).await;
        assert_eq!(answer.status, StatusCode::FORBIDDEN);
        assert_error(&answer.body, "password_wrong");
    }
    let answer = change_password(&app, &cookie, ADMIN_PASSWORD, USER_PASSWORD).await;
    assert_eq!(answer.status, StatusCode::TOO_MANY_REQUESTS);
    assert_error(&answer.body, "too_many_attempts");

    // Nothing changed, and signing in does not wait for it.
    let answer = sign_in(&app, "alex@example.com", ADMIN_PASSWORD).await;
    assert_eq!(answer.status, StatusCode::OK);
}

// Confirming the email (issue #98).

/// `PATCH /api/me`: a private route an account that must confirm can't use.
async fn rename(app: &Router, cookie: &str) -> Answer {
    let body = json!({ "name": "Mia Lund" });
    call(app, Method::PATCH, "/api/me", Some(cookie), Some(body)).await
}

async fn confirm(app: &Router, cookie: &str, code: &str) -> Answer {
    let body = json!({ "code": code });
    call(
        app,
        Method::POST,
        "/api/me/email/confirm",
        Some(cookie),
        Some(body),
    )
    .await
}

/// As if the last code had gone more than a minute ago.
async fn a_minute_passes(pool: &PgPool) {
    sqlx::query("UPDATE email_codes SET sent_at = sent_at - interval '61 seconds'")
        .execute(pool)
        .await
        .unwrap();
}

/// Signs Mia up in Portuguese; returns her cookie.
async fn mia_signs_up(app: &Router) -> String {
    let answer = call_with(
        app,
        Method::POST,
        "/api/sign-up",
        &[("accept-language", "pt-BR,pt;q=0.9,en;q=0.8")],
        Some(newcomer()),
    )
    .await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    answer.session_cookie()
}

#[sqlx::test(migrations = "../../migrations")]
async fn without_smtp_sign_up_stays_closed(pool: PgPool) {
    let state = AppState::new(pool.clone()).with_sign_up(SignUp::Open);
    state.setup.set(CODE);
    let app = app(state);
    admin(&app).await;
    let status = call(&app, Method::GET, "/api/setup", None, None).await;
    assert_eq!(status.body["sign_up_open"], false);
    let answer = call(&app, Method::POST, "/api/sign-up", None, Some(newcomer())).await;
    assert_eq!(answer.status, StatusCode::FORBIDDEN);
    assert_error(&answer.body, "sign_up_closed");
    assert_eq!(users(&pool).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_new_account_uses_rahvo_once_it_types_the_code_it_was_sent(pool: PgPool) {
    let (app, mailer) = mail_server(pool.clone());
    let alex = admin(&app).await;
    sqlx::query("UPDATE users SET email_confirmed_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    let mia = mia_signs_up(&app).await;

    // One email, in her language, from the server's sender.
    let sent = mailer.sent();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].to, "mia@example.com");
    let code = code_sent_to(&mailer, "mia@example.com");
    assert_eq!(sent[0].subject, format!("Seu código do Rahvo: {code}"));
    assert!(sent[0].text.starts_with("Olá Mia,"), "{}", sent[0].text);
    // Where to write, which is also where a reply goes.
    assert!(
        sent[0].text.contains("escreva para support@rahvo.app."),
        "{}",
        sent[0].text
    );

    // Until then: who she is, and nothing else.
    let me = call(&app, Method::GET, "/api/me", Some(&mia), None).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["email_confirmation"]["can_send"], true);
    assert_eq!(me.body["email_confirmation"]["code_sent"], true);
    assert_eq!(
        me.body["email_confirmation"]["contact"],
        "support@rahvo.app"
    );
    let answer = rename(&app, &mia).await;
    assert_eq!(answer.status, StatusCode::FORBIDDEN);
    assert_error(&answer.body, "email_unconfirmed");
    let answer = call(&app, Method::GET, "/api/categories", Some(&mia), None).await;
    assert_eq!(answer.status, StatusCode::FORBIDDEN);
    assert_error(&answer.body, "email_unconfirmed");
    // Alex, confirmed, is not held up.
    assert_eq!(rename(&app, &alex).await.status, StatusCode::OK);

    let wrong = if code == "000000" { "111111" } else { "000000" };
    let answer = confirm(&app, &mia, wrong).await;
    assert_eq!(answer.status, StatusCode::BAD_REQUEST);
    assert_error(&answer.body, "code_wrong");

    // Spaces don't matter.
    let typed = format!(" {} {} ", &code[..3], &code[3..]);
    let answer = confirm(&app, &mia, &typed).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(answer.body["email_confirmation"], Value::Null);
    assert_eq!(rename(&app, &mia).await.status, StatusCode::OK);

    // Once is enough.
    let answer = confirm(&app, &mia, &code).await;
    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_error(&answer.body, "email_confirmed");
    let answer = call(&app, Method::POST, "/api/me/email/code", Some(&mia), None).await;
    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_eq!(mailer.sent().len(), 1);

    // Only the code's hash was kept, and it is gone.
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM email_codes")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn another_code_waits_a_minute_and_replaces_the_last(pool: PgPool) {
    let (app, mailer) = mail_server(pool.clone());
    admin(&app).await;
    let mia = mia_signs_up(&app).await;
    let first = code_sent_to(&mailer, "mia@example.com");

    let answer = call(&app, Method::POST, "/api/me/email/code", Some(&mia), None).await;
    assert_eq!(answer.status, StatusCode::TOO_MANY_REQUESTS);
    assert_error(&answer.body, "code_recently_sent");
    let wait: u32 = answer.headers["retry-after"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((59..=60).contains(&wait), "{wait}");
    assert_eq!(mailer.sent().len(), 1);

    a_minute_passes(&pool).await;
    let answer = call_with(
        &app,
        Method::POST,
        "/api/me/email/code",
        &[("cookie", &mia), ("accept-language", "en-GB")],
        None,
    )
    .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(answer.body["email_confirmation"]["code_sent"], true);
    assert!(
        answer.body["email_confirmation"]["resend_in_seconds"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert_eq!(mailer.sent().len(), 2);
    assert!(mailer.sent()[1].subject.starts_with("Your Rahvo code"));
    let second = code_sent_to(&mailer, "mia@example.com");

    if first != second {
        let answer = confirm(&app, &mia, &first).await;
        assert_error(&answer.body, "code_wrong");
    }
    let answer = confirm(&app, &mia, &second).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_code_takes_five_wrong_tries_then_a_new_one_is_needed(pool: PgPool) {
    let (app, mailer) = mail_server(pool.clone());
    admin(&app).await;
    let mia = mia_signs_up(&app).await;
    let code = code_sent_to(&mailer, "mia@example.com");
    let wrong = if code == "000000" { "111111" } else { "000000" };
    for left in (1..=4).rev() {
        let answer = confirm(&app, &mia, wrong).await;
        assert_error(&answer.body, "code_wrong");
        let message = answer.body["error"]["message"].as_str().unwrap();
        assert!(message.contains(&left.to_string()), "{message}");
    }
    let answer = confirm(&app, &mia, wrong).await;
    assert_eq!(answer.status, StatusCode::BAD_REQUEST);
    assert_error(&answer.body, "code_expired");
    let me = call(&app, Method::GET, "/api/me", Some(&mia), None).await;
    assert_eq!(me.body["email_confirmation"]["code_sent"], false);

    // Five failures: the next try waits too, right code or not.
    let answer = confirm(&app, &mia, &code).await;
    assert_eq!(answer.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(answer.headers.contains_key("retry-after"));

    let confirmed: bool = sqlx::query_scalar(
        "SELECT email_confirmed_at IS NOT NULL FROM users WHERE email = 'mia@example.com'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!confirmed);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_expired_code_confirms_nothing(pool: PgPool) {
    let (app, mailer) = mail_server(pool.clone());
    admin(&app).await;
    let mia = mia_signs_up(&app).await;
    let code = code_sent_to(&mailer, "mia@example.com");
    sqlx::query("UPDATE email_codes SET expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();
    let answer = confirm(&app, &mia, &code).await;
    assert_eq!(answer.status, StatusCode::BAD_REQUEST);
    assert_error(&answer.body, "code_expired");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_wrong_email_is_corrected_and_the_code_goes_to_the_right_one(pool: PgPool) {
    let (app, mailer) = mail_server(pool.clone());
    admin(&app).await;
    let mia = mia_signs_up(&app).await;
    let old = code_sent_to(&mailer, "mia@example.com");
    let change = |email: &str| json!({ "email": email });

    // Not before the minute is up.
    let answer = call(
        &app,
        Method::PUT,
        "/api/me/email",
        Some(&mia),
        Some(change("mia.lund@example.com")),
    )
    .await;
    assert_eq!(answer.status, StatusCode::TOO_MANY_REQUESTS);
    a_minute_passes(&pool).await;

    let answer = call(
        &app,
        Method::PUT,
        "/api/me/email",
        Some(&mia),
        Some(change("Alex@example.com")),
    )
    .await;
    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_error(&answer.body, "email_taken");
    let answer = call(
        &app,
        Method::PUT,
        "/api/me/email",
        Some(&mia),
        Some(change("nope")),
    )
    .await;
    assert_eq!(answer.status, StatusCode::BAD_REQUEST);

    let answer = call(
        &app,
        Method::PUT,
        "/api/me/email",
        Some(&mia),
        Some(change(" Mia.Lund@Example.com")),
    )
    .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(answer.body["email"], "mia.lund@example.com");
    assert_eq!(answer.body["email_confirmation"]["code_sent"], true);
    let new = code_sent_to(&mailer, "mia.lund@example.com");

    // The code sent to the wrong email no longer counts.
    if old != new {
        assert_error(&confirm(&app, &mia, &old).await.body, "code_wrong");
    }
    assert_eq!(confirm(&app, &mia, &new).await.status, StatusCode::OK);
    // She signs in with the right email now.
    assert_eq!(
        sign_in(&app, "mia.lund@example.com", USER_PASSWORD)
            .await
            .status,
        StatusCode::OK
    );

    // A confirmed email doesn't change this way.
    let answer = call(
        &app,
        Method::PUT,
        "/api/me/email",
        Some(&mia),
        Some(change("mia@example.com")),
    )
    .await;
    assert_eq!(answer.status, StatusCode::CONFLICT);
    assert_error(&answer.body, "email_confirmed");
}

/// Accounts from before email (issue #98): asked once, at their next visit,
/// when the server sends email; untouched while it doesn't.
#[sqlx::test(migrations = "../../migrations")]
async fn accounts_that_exist_confirm_their_email_once_the_server_sends_it(pool: PgPool) {
    let before = server(pool.clone());
    let alex = admin(&before).await;
    let me = call(&before, Method::GET, "/api/me", Some(&alex), None).await;
    assert_eq!(me.body["email_confirmation"], Value::Null);
    assert_eq!(rename(&before, &alex).await.status, StatusCode::OK);

    let (after, mailer) = mail_server(pool.clone());
    // The session they had is held up too.
    let me = call(&after, Method::GET, "/api/me", Some(&alex), None).await;
    assert_eq!(
        me.body["email_confirmation"],
        json!({
            "can_send": true,
            "code_sent": false,
            "resend_in_seconds": 0,
            "contact": "support@rahvo.app",
        })
    );
    assert_error(&rename(&after, &alex).await.body, "email_unconfirmed");

    let answer = call(
        &after,
        Method::POST,
        "/api/me/email/code",
        Some(&alex),
        None,
    )
    .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let code = code_sent_to(&mailer, "alex@example.com");
    assert_eq!(confirm(&after, &alex, &code).await.status, StatusCode::OK);
    assert_eq!(rename(&after, &alex).await.status, StatusCode::OK);
}

/// Without email, the accounts whose email nobody vouched for wait; the rest
/// work as before.
#[sqlx::test(migrations = "../../migrations")]
async fn without_smtp_only_accounts_that_signed_up_wait(pool: PgPool) {
    let (with_mail, _) = mail_server(pool.clone());
    admin(&with_mail).await;
    let mia = mia_signs_up(&with_mail).await;

    let without = server(pool.clone());
    let alex = sign_in(&without, "alex@example.com", ADMIN_PASSWORD)
        .await
        .session_cookie();
    assert_eq!(rename(&without, &alex).await.status, StatusCode::OK);

    let me = call(&without, Method::GET, "/api/me", Some(&mia), None).await;
    assert_eq!(me.body["email_confirmation"]["can_send"], false);
    assert_eq!(me.body["email_confirmation"]["contact"], Value::Null);
    assert_error(&rename(&without, &mia).await.body, "email_unconfirmed");
    a_minute_passes(&pool).await;
    let answer = call(
        &without,
        Method::POST,
        "/api/me/email/code",
        Some(&mia),
        None,
    )
    .await;
    assert_eq!(answer.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_error(&answer.body, "mail_unavailable");
    // She can still sign out.
    let answer = call(&without, Method::DELETE, "/api/session", Some(&mia), None).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);
}
