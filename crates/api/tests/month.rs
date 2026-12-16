//! The month, the record and the plan, against Postgres (see `db.rs` for
//! `DATABASE_URL`). The rules are tested in `rahvo-domain`; here, what is read
//! and stored, and that no one sees another user's money.

mod common;

use std::collections::HashSet;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use common::{assert_error, call};
use rahvo_api::{AppState, app};
use serde_json::{Value, json};
use sqlx::PgPool;

const TODAY: &str = "today=2026-12-18";

/// A signed-in user of the API.
struct User<'a> {
    app: &'a Router,
    cookie: String,
}

impl User<'_> {
    async fn try_to(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let answer = call(self.app, method, path, Some(&self.cookie), body).await;
        (answer.status, answer.body)
    }

    async fn get(&self, path: &str) -> Value {
        let (status, body) = self.try_to(Method::GET, path, None).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        body
    }

    /// Creates something and returns its id.
    async fn add(&self, path: &str, body: Value) -> String {
        let (status, body) = self.try_to(Method::POST, path, Some(body)).await;
        assert_eq!(status, StatusCode::CREATED, "{path}: {body}");
        body["id"].as_str().unwrap().to_owned()
    }

    async fn put(&self, path: &str, body: Value) {
        let (status, body) = self.try_to(Method::PUT, path, Some(body)).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{path}: {body}");
    }

    async fn delete(&self, path: &str) {
        let (status, body) = self.try_to(Method::DELETE, path, None).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{path}: {body}");
    }

    async fn refused(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        status: StatusCode,
        code: &str,
    ) {
        let (got, answer) = self.try_to(method, path, body).await;
        assert_eq!(got, status, "{path}: {answer}");
        assert_error(&answer, code);
    }

    async fn month(&self) -> Value {
        self.get(&format!("/api/month?{TODAY}")).await["month"].clone()
    }

    async fn account(&self, currency: &str) -> String {
        self.add(
            "/api/accounts",
            json!({ "name": "Main", "kind": "checking", "currency": currency }),
        )
        .await
    }

    async fn book(&self, account: &str, on: &str, amount_minor: i64, who: &str) -> String {
        self.add(
            "/api/transactions",
            json!({
                "account_id": account,
                "booked_on": on,
                "amount_minor": amount_minor,
                "description": who,
                "counterparty_name": who,
                "plan_item_id": null,
            }),
        )
        .await
    }

    async fn plan(&self, kind: &str, name: &str, amount_minor: i64, due: Option<u32>) -> String {
        self.add(
            "/api/plan-items",
            json!({
                "type": kind,
                "name": name,
                "amount_minor": amount_minor,
                "due_day": due,
                "applies_from": "2026-10-01",
            }),
        )
        .await
    }

    /// Three salaries, the last on 27 November; returns its id.
    async fn salaries(&self, account: &str) -> String {
        self.book(account, "2026-09-28", 245_000, "Northwind Ltd")
            .await;
        self.book(account, "2026-10-28", 245_000, "Northwind Ltd")
            .await;
        self.book(account, "2026-11-27", 245_000, "Northwind Ltd")
            .await
    }
}

/// The admin, and a second user.
async fn two_users(app: &Router) -> (User<'_>, User<'_>) {
    let setup = json!({
        "code": "k7qm 4tpa",
        "name": "Alex Doe",
        "email": "alex@example.com",
        "password": "a long admin passphrase",
    });
    let answer = call(app, Method::POST, "/api/setup", None, Some(setup)).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    let alex = User {
        app,
        cookie: answer.session_cookie(),
    };
    alex.add(
        "/api/users",
        json!({ "name": "Rui", "email": "rui@example.com", "password": "another long passphrase" }),
    )
    .await;
    let rui = sign_in(app, "rui@example.com", "another long passphrase").await;
    (alex, rui)
}

async fn sign_in<'a>(app: &'a Router, email: &str, password: &str) -> User<'a> {
    let body = json!({ "email": email, "password": password });
    let answer = call(app, Method::POST, "/api/session", None, Some(body)).await;
    assert!(
        answer.status.is_success(),
        "{email}: {} {}",
        answer.status,
        answer.body
    );
    User {
        app,
        cookie: answer.session_cookie(),
    }
}

fn server(pool: PgPool) -> Router {
    let state = AppState::new(pool);
    state.setup.set("K7QM-4TPA");
    app(state)
}

#[sqlx::test(migrations = "../../migrations")]
async fn there_is_no_month_without_data(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    assert_eq!(
        alex.get(&format!("/api/month?{TODAY}")).await,
        json!({ "today": "2026-12-18", "currency": "EUR", "month": null })
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn confirming_the_salary_moves_the_month_to_payday(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    let salary = alex.salaries(&account).await;
    alex.book(&account, "2026-12-04", -1_890, "Pharmacy").await;

    let before = alex.month().await;
    assert_eq!(before["period"]["ending"], "calendar_month");
    assert_eq!(before["period"]["start"], "2026-12-01");
    let suggestion = &before["signals"]["suggestion"];
    assert_eq!(suggestion["payer"], "Northwind Ltd");
    assert_eq!(suggestion["transaction_id"], salary.as_str());
    assert_eq!(
        suggestion["arrived_on"],
        json!(["2026-11-27", "2026-10-28", "2026-09-28"])
    );

    alex.put(
        &format!("/api/main-income?{TODAY}"),
        json!({ "transaction_id": salary }),
    )
    .await;
    let after = alex.month().await;
    assert_eq!(after["period"]["ending"], "salary");
    assert_eq!(after["period"]["start"], "2026-11-27");
    assert_eq!(after["period"]["month"], "2026-12-01");
    assert_eq!(after["cascade"]["income_minor"], 245_000);
    assert_eq!(after["cascade"]["unplanned_minor"], 1_890);
    assert_eq!(after["signals"]["suggestion"], Value::Null);
    assert_eq!(after["main_income"]["payer"], "Northwind Ltd");
    assert_eq!(after["income"][0]["main_income"], true);

    alex.delete("/api/main-income").await;
    assert_eq!(alex.month().await["period"]["start"], "2026-12-01");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_declined_payer_is_not_suggested_again(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    let salary = alex.salaries(&account).await;
    let (status, _) = alex
        .try_to(
            Method::POST,
            &format!("/api/main-income/declined?{TODAY}"),
            Some(json!({ "transaction_id": salary })),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(alex.month().await["signals"]["suggestion"], Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn money_out_is_not_a_salary(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    let spent = alex.book(&account, "2026-12-04", -1_890, "Pharmacy").await;
    alex.refused(
        Method::PUT,
        &format!("/api/main-income?{TODAY}"),
        Some(json!({ "transaction_id": spent })),
        StatusCode::BAD_REQUEST,
        "not_income",
    )
    .await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_plan_is_reserved_paid_and_skipped(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    let insurance = alex.plan("fixed", "Home insurance", 12_000, Some(10)).await;
    let groceries = alex.plan("variable", "Groceries", 40_000, None).await;
    alex.book(&account, "2026-12-01", 100_000, "Northwind Ltd")
        .await;

    let month = alex.month().await;
    assert_eq!(month["cascade"]["free_now_minor"], 48_000);
    assert_eq!(month["items"][0]["status"], "missing");
    assert_eq!(month["signals"]["missing"], json!([insurance]));

    // Skipped, its money is free; expected again, it is reserved.
    let skip = format!("/api/plan-items/{insurance}/skips/2026-12-18?{TODAY}");
    alex.put(&skip, json!({})).await;
    alex.put(&skip, json!({})).await;
    assert_eq!(alex.month().await["cascade"]["free_now_minor"], 60_000);
    alex.delete(&skip).await;
    assert_eq!(alex.month().await["cascade"]["free_now_minor"], 48_000);

    // Over the envelope, the excess is only on its own line.
    let shopping = alex.book(&account, "2026-12-05", -45_000, "Market").await;
    let link = format!("/api/transactions/{shopping}/plan-item");
    alex.put(&link, json!({ "plan_item_id": groceries })).await;
    let month = alex.month().await;
    assert_eq!(month["cascade"]["variable_minor"], 40_000);
    assert_eq!(month["cascade"]["overrun_minor"], 5_000);
    assert_eq!(month["cascade"]["unplanned_minor"], 0);
    assert_eq!(month["cascade"]["free_now_minor"], 43_000);

    alex.put(&link, json!({ "plan_item_id": null })).await;
    assert_eq!(alex.month().await["cascade"]["unplanned_minor"], 45_000);
    alex.put(
        &format!("/api/transactions/{shopping}/flow"),
        json!({ "flow": "ignored" }),
    )
    .await;
    assert_eq!(alex.month().await["cascade"]["free_now_minor"], 48_000);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_plan_item_changes_from_a_month_on(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    alex.book(&account, "2026-11-05", 100_000, "Northwind Ltd")
        .await;
    let phone = alex.plan("fixed", "Phone", 2_500, Some(25)).await;
    let (status, _) = alex
        .try_to(
            Method::POST,
            &format!("/api/plan-items/{phone}/versions"),
            Some(json!({
                "applies_from": "2026-12-01",
                "name": "Phone and internet",
                "amount_minor": 4_000,
                "due_day": 25,
                "active": true,
            })),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    assert_eq!(alex.month().await["items"][0]["name"], "Phone and internet");
    let november = alex
        .get(&format!("/api/month?{TODAY}&period=2026-11-15"))
        .await;
    assert_eq!(november["month"]["items"][0]["name"], "Phone");
    assert_eq!(november["month"]["items"][0]["planned_minor"], 2_500);
    assert_eq!(
        alex.get("/api/plan-items").await[0]["versions"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_user_moves_a_start_and_takes_it_back(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    let salary = alex.salaries(&account).await;
    alex.put(
        &format!("/api/main-income?{TODAY}"),
        json!({ "transaction_id": salary }),
    )
    .await;

    let start = |day: &str| format!("/api/period-starts/{day}?{TODAY}");
    alex.put(&start("2026-11-29"), json!({ "replaces": "2026-11-27" }))
        .await;
    // Moved again, it still replaces the start of the 27th.
    alex.put(&start("2026-12-01"), json!({ "replaces": "2026-11-29" }))
        .await;
    let period = alex.month().await["period"].clone();
    assert_eq!(period["start"], "2026-12-01");
    assert_eq!(period["start_set"], true);

    alex.delete(&start("2026-12-01")).await;
    assert_eq!(alex.month().await["period"]["start"], "2026-11-27");
    alex.refused(
        Method::PUT,
        &start("2026-12-19"),
        Some(json!({ "replaces": null })),
        StatusCode::BAD_REQUEST,
        "date_in_future",
    )
    .await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_user_chooses_what_to_carry(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    alex.book(&account, "2026-11-05", 100_000, "Northwind Ltd")
        .await;
    alex.book(&account, "2026-11-06", -40_000, "Dentist").await;

    let carried = || async {
        let month = alex.month().await;
        assert_eq!(month["previous"]["result_minor"], 60_000);
        month["cascade"]["carried_minor"].clone()
    };
    let carry = format!("/api/periods/2026-11-30/carry?{TODAY}");
    assert_eq!(carried().await, 60_000);
    assert_eq!(alex.month().await["just_closed"], true);
    // Choosing ends the question, even when the choice is the default.
    alex.put(&carry, json!({ "kind": "all" })).await;
    assert_eq!(carried().await, 60_000);
    assert_eq!(alex.month().await["just_closed"], false);
    alex.put(&carry, json!({ "kind": "part", "amount_minor": 10_000 }))
        .await;
    assert_eq!(carried().await, 10_000);
    assert_eq!(alex.month().await["just_closed"], false);
    alex.put(&carry, json!({ "kind": "nothing" })).await;
    assert_eq!(carried().await, 0);
    alex.put(&carry, json!({ "kind": "all" })).await;
    assert_eq!(carried().await, 60_000);

    alex.refused(
        Method::PUT,
        &format!("/api/periods/2026-12-02/carry?{TODAY}"),
        Some(json!({ "kind": "all" })),
        StatusCode::CONFLICT,
        "period_open",
    )
    .await;
    alex.refused(
        Method::GET,
        &format!("/api/month?{TODAY}&period=2025-01-01"),
        None,
        StatusCode::NOT_FOUND,
        "not_found",
    )
    .await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn other_currencies_are_left_out_and_counted(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let euros = alex.account("EUR").await;
    let reais = alex.account("BRL").await;
    alex.book(&euros, "2026-12-01", 100_000, "Northwind Ltd")
        .await;
    alex.book(&euros, "2026-12-02", -1_000, "Market").await;
    alex.book(&reais, "2026-12-03", -9_900, "Padaria").await;

    let view = alex.get(&format!("/api/month?{TODAY}")).await;
    assert_eq!(view["currency"], "EUR");
    assert_eq!(view["month"]["cascade"]["free_now_minor"], 99_000);
    assert_eq!(view["month"]["other_currencies"], 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn bad_input_is_refused_with_its_own_code(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    let spent = alex.book(&account, "2026-12-04", -1_890, "Pharmacy").await;
    let bad = StatusCode::BAD_REQUEST;
    let tx = |amount: i64| {
        json!({ "account_id": account, "booked_on": "2026-12-01", "amount_minor": amount,
                "description": "", "counterparty_name": null, "plan_item_id": null })
    };
    for (method, path, body, code) in [
        (
            Method::POST,
            "/api/accounts",
            Some(json!({ "name": " ", "kind": "checking", "currency": "EUR" })),
            "name_missing",
        ),
        (
            Method::POST,
            "/api/transactions",
            Some(tx(0)),
            "amount_invalid",
        ),
        (Method::GET, "/api/month?today=soon", None, "bad_request"),
        (
            Method::DELETE,
            "/api/transactions/not-an-id",
            None,
            "bad_request",
        ),
        (
            Method::PUT,
            &format!("/api/transactions/{spent}/flow"),
            Some(json!({ "flow": "saving" })),
            "flow_derived",
        ),
    ] {
        alex.refused(method, path, body, bad, code).await;
    }
}

/// Spec 01: an imported transaction can't be edited or removed, not even by a
/// query of ours; one written by hand can only be voided.
#[sqlx::test(migrations = "../../migrations")]
async fn the_record_is_insert_only(pool: PgPool) {
    let app = server(pool.clone());
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    let manual = alex.book(&account, "2026-12-04", -1_890, "Pharmacy").await;
    let imported: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO transactions
             (user_id, account_id, currency, source, provider_tx_id, booked_on, amount_minor)
         SELECT user_id, id, currency, 'import', 'bank-1', '2026-12-05', -500 FROM accounts
         RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    for change in [
        "UPDATE transactions SET amount_minor = 1",
        "UPDATE transactions SET description = 'x' WHERE source = 'manual'",
        "UPDATE transactions SET voided_at = now() WHERE source = 'import'",
    ] {
        assert!(
            sqlx::query(change).execute(&pool).await.is_err(),
            "{change}"
        );
    }
    alex.refused(
        Method::DELETE,
        &format!("/api/transactions/{imported}"),
        None,
        StatusCode::CONFLICT,
        "transaction_imported",
    )
    .await;

    alex.delete(&format!("/api/transactions/{manual}")).await;
    let left = alex
        .get("/api/transactions?from=2026-12-01&to=2026-12-31")
        .await;
    assert_eq!(left.as_array().unwrap().len(), 1);
    assert_eq!(left[0]["id"], imported.to_string());
    assert_eq!(left[0]["manual"], false);
    assert_eq!(left[0]["flow"], "expense");
}

/// VISION principle 8: to the others, a user's rows don't exist.
#[sqlx::test(migrations = "../../migrations")]
async fn no_one_reaches_another_users_money(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let account = alex.account("EUR").await;
    let salary = alex.salaries(&account).await;
    let phone = alex.plan("fixed", "Phone", 2_500, Some(5)).await;

    assert_eq!(
        rui.get(&format!("/api/month?{TODAY}")).await["month"],
        Value::Null
    );
    for path in ["/api/accounts", "/api/transactions", "/api/plan-items"] {
        assert_eq!(rui.get(path).await, json!([]), "{path}");
    }

    let own_account = rui.account("EUR").await;
    let own_tx = rui.book(&own_account, "2026-12-01", -100, "Shop").await;
    let booking = |account: &str, item: Option<&str>| {
        json!({ "account_id": account, "booked_on": "2026-12-01", "amount_minor": -100,
                "description": "", "counterparty_name": null, "plan_item_id": item })
    };
    let pointing = json!({ "transaction_id": salary });
    for (method, path, body) in [
        (
            Method::POST,
            "/api/transactions".to_owned(),
            Some(booking(&account, None)),
        ),
        (
            Method::POST,
            "/api/transactions".to_owned(),
            Some(booking(&own_account, Some(&phone))),
        ),
        (Method::DELETE, format!("/api/transactions/{salary}"), None),
        (
            Method::PUT,
            format!("/api/transactions/{salary}/flow"),
            Some(json!({ "flow": "ignored" })),
        ),
        (
            Method::PUT,
            format!("/api/transactions/{salary}/plan-item"),
            Some(json!({ "plan_item_id": null })),
        ),
        (
            Method::PUT,
            format!("/api/transactions/{own_tx}/plan-item"),
            Some(json!({ "plan_item_id": phone })),
        ),
        (
            Method::POST,
            format!("/api/plan-items/{phone}/versions"),
            Some(
                json!({ "applies_from": "2026-12-01", "name": "x", "amount_minor": 1,
                         "due_day": null, "active": false }),
            ),
        ),
        (
            Method::PUT,
            format!("/api/plan-items/{phone}/skips/2026-12-01?{TODAY}"),
            None,
        ),
        (
            Method::PUT,
            format!("/api/main-income?{TODAY}"),
            Some(pointing.clone()),
        ),
        (
            Method::POST,
            format!("/api/main-income/declined?{TODAY}"),
            Some(pointing),
        ),
    ] {
        rui.refused(method, &path, body, StatusCode::NOT_FOUND, "not_found")
            .await;
    }
    // A refused booking leaves nothing behind.
    assert_eq!(
        rui.get("/api/transactions").await.as_array().unwrap().len(),
        1
    );
    assert_eq!(alex.month().await["items"][0]["name"], "Phone");
}

/// The preview's fake data shows every state of the design, whatever the day,
/// and loading it again changes nothing.
#[sqlx::test(migrations = "../../migrations")]
async fn the_preview_shows_every_state_of_the_month(pool: PgPool) {
    let seed = include_str!("../../../deploy/preview/seed.sql");
    for _ in 0..2 {
        sqlx::raw_sql(seed).execute(&pool).await.unwrap();
    }
    let today: String = sqlx::query_scalar("SELECT current_date::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    let app = server(pool);
    let view = async |who: &str| {
        let user = sign_in(&app, &format!("{who}@example.com"), "rahvo preview only").await;
        user.get(&format!("/api/month?today={today}")).await["month"].clone()
    };

    let normal = view("alex").await;
    assert_eq!(normal["cascade"]["income_minor"], 249_500);
    assert_eq!(normal["cascade"]["carried_minor"], -8_000);
    assert_eq!(normal["cascade"]["free_to_spend_minor"], 22_260);
    assert_eq!(normal["cascade"]["unplanned_minor"], 8_840);
    assert_eq!(normal["cascade"]["overrun_minor"], 2_150);
    assert_eq!(normal["cascade"]["free_now_minor"], 11_270);
    assert_eq!(normal["period"]["day"], 22);
    assert_eq!(normal["signals"]["heavier"], Value::Null);
    assert_eq!(normal["signals"]["missing"], json!([]));

    let over = view("over").await;
    assert_eq!(over["cascade"]["free_now_minor"], -11_350);
    assert_eq!(over["signals"]["heavier"]["so_far_minor"], 33_610);
    assert_eq!(over["signals"]["heavier"]["usual_minor"], 15_000);

    let late = view("late").await;
    assert_eq!(late["period"]["expected"]["late"], true);
    assert_eq!(late["signals"]["missing"].as_array().unwrap().len(), 1);

    let calendar = view("calendar").await;
    assert_eq!(calendar["period"]["ending"], "calendar_month");
    assert_eq!(calendar["signals"]["suggestion"]["payer"], "Northwind Ltd");

    let close = view("close").await;
    assert_eq!(close["just_closed"], true);
    assert_eq!(close["previous"]["result_minor"], -8_000);
    assert_eq!(close["cascade"]["free_now_minor"], 17_000);

    // Whatever the day the preview starts on, no two months share a name.
    let user = sign_in(&app, "close@example.com", "rahvo preview only").await;
    let mut month = close;
    let mut names = vec![month["period"]["month"].clone()];
    while let Some(start) = month["previous"]["start"].as_str() {
        let path = format!("/api/month?today={today}&period={start}");
        month = user.get(&path).await["month"].clone();
        names.push(month["period"]["month"].clone());
    }
    assert!(names.len() > 6, "{names:?}");
    let distinct: HashSet<String> = names.iter().map(Value::to_string).collect();
    assert_eq!(distinct.len(), names.len(), "{names:?}");

    assert_eq!(view("new").await, Value::Null);
}
