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
    assert_eq!(after["main_income"]["account"], Value::Null);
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

/// A credit whose bank names no payer: only the description says what it is.
async fn unnamed(user: &User<'_>, account: &str, on: &str, amount_minor: i64) -> String {
    let reference = on.replace('-', "");
    user.add(
        "/api/transactions",
        json!({
            "account_id": account,
            "booked_on": on,
            "amount_minor": amount_minor,
            "description": format!("PAGAMENTO DE VENCIMENTO {reference}"),
            "counterparty_name": null,
            "plan_item_id": null,
        }),
    )
    .await
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_salary_without_a_payer_is_known_by_its_description(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    for on in ["2026-08-28", "2026-09-28"] {
        unnamed(&alex, &account, on, 245_000).await;
    }
    let salary = unnamed(&alex, &account, "2026-10-28", 245_000).await;

    // Asked in November: a suggestion is only for a salary still arriving.
    let november = alex.get("/api/month?today=2026-11-10").await;
    let suggestion = november["month"]["signals"]["suggestion"].clone();
    assert_eq!(suggestion["payer"], "PAGAMENTO DE VENCIMENTO", "{november}");
    assert_eq!(suggestion["account"], "Main");
    assert_eq!(suggestion["transaction_id"], salary.as_str());

    alex.put(
        &format!("/api/main-income?{TODAY}"),
        json!({ "transaction_id": salary }),
    )
    .await;
    // The next month's, with another reference, is recognised; one with the
    // same words and a very different amount is not.
    let next = unnamed(&alex, &account, "2026-11-27", 250_000).await;
    let other = unnamed(&alex, &account, "2026-11-30", 30_000).await;
    let month = alex.month().await;
    assert_eq!(month["period"]["ending"], "salary");
    assert_eq!(month["period"]["start"], "2026-11-27");
    let main = &month["main_income"];
    assert_eq!(main["payer"], "PAGAMENTO DE VENCIMENTO");
    assert_eq!(main["account"], "Main");
    assert_eq!(main["day"], 28);
    let is_main = |id: &str| {
        month["income"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tx| tx["id"] == id)
            .map(|tx| tx["main_income"].clone())
    };
    assert_eq!(is_main(&next), Some(json!(true)));
    assert_eq!(is_main(&other), Some(json!(false)));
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
    assert_eq!(month["items"][0]["payments"], json!([]));
    assert_eq!(month["signals"]["missing"], json!([insurance]));

    // Skipped, its money is free; expected again, it is reserved.
    let skip = format!("/api/plan-items/{insurance}/skips/2026-12-18?{TODAY}");
    alex.put(&skip, json!({})).await;
    alex.put(&skip, json!({})).await;
    assert_eq!(alex.month().await["cascade"]["free_now_minor"], 60_000);
    alex.delete(&skip).await;
    assert_eq!(alex.month().await["cascade"]["free_now_minor"], 48_000);

    // A skipped envelope reserves nothing either.
    let skip = format!("/api/plan-items/{groceries}/skips/2026-12-01?{TODAY}");
    alex.put(&skip, json!({})).await;
    let month = alex.month().await;
    assert_eq!(month["cascade"]["variable_minor"], 0);
    assert_eq!(month["cascade"]["free_now_minor"], 88_000);
    assert_eq!(month["items"][1]["status"], "skipped");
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
    // The item opens the transactions behind it.
    let envelope = month["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == groceries)
        .unwrap();
    assert_eq!(envelope["over_minor"], 5_000);
    assert_eq!(
        envelope["payments"],
        json!([{
            "id": shopping,
            "booked_on": "2026-12-05",
            "amount_minor": -45_000,
            "name": "Market",
            "account": "Main",
            "main_income": false, "instalment": null,
            "category": null,
            "other_side": null,
        }])
    );

    alex.put(&link, json!({ "plan_item_id": null })).await;
    assert_eq!(alex.month().await["cascade"]["unplanned_minor"], 45_000);
    alex.put(
        &format!("/api/transactions/{shopping}/flow"),
        json!({ "flow": "ignored" }),
    )
    .await;
    assert_eq!(alex.month().await["cascade"]["free_now_minor"], 48_000);
}

fn repeating(name: &str, amount_minor: i64, repeat: Value) -> Value {
    json!({
        "type": "fixed",
        "name": name,
        "amount_minor": amount_minor,
        "due_day": 9,
        "applies_from": "2026-12-01",
        "repeat": repeat,
    })
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_item_may_come_less_often_than_every_month(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let account = alex.account("EUR").await;
    alex.book(&account, "2026-12-01", 100_000, "Northwind Ltd")
        .await;
    let domain = json!({ "kind": "every_months", "every": 12, "on": "2027-03-14" });
    let domain = repeating("Website domain", 1_500, domain);
    let domain = alex.add("/api/plan-items", domain).await;
    let barber = json!({ "kind": "about_weeks", "every": 6, "to": 8, "on": "2026-10-30" });
    let barber = alex
        .add("/api/plan-items", repeating("Barber", 2_200, barber))
        .await;
    let dentist = json!({ "kind": "once", "on": "2027-01-21" });
    let dentist = alex
        .add("/api/plan-items", repeating("Dentist", 9_000, dentist))
        .await;

    // What was written comes back, with what was left to Rahvo.
    let plan = alex.get("/api/plan-items").await;
    let versions: Vec<&Value> = (0..3).map(|at| &plan[at]["versions"][0]).collect();
    assert_eq!(
        versions[0]["repeat"],
        json!({ "kind": "every_months", "every": 12, "on": "2027-03-14" })
    );
    assert_eq!(
        versions[0]["spread"], true,
        "a part every month, by default"
    );
    assert_eq!(versions[0]["due_day"], Value::Null);
    assert_eq!(
        versions[1]["repeat"],
        json!({ "kind": "about_weeks", "every": 6, "to": 8, "on": "2026-10-30" })
    );
    assert_eq!(versions[1]["spread"], false);

    // December: a quarter of the domain, and the barber, from 11 December on.
    let month = alex.month().await;
    assert_eq!(month["cascade"]["fixed_minor"], 375 + 2_200);
    assert_eq!(month["items"].as_array().unwrap().len(), 2);
    assert_eq!(month["items"][0]["status"], "put_aside");
    assert_eq!(
        month["items"][0]["rhythm"]["part"],
        json!({
            "amount_minor": 375,
            "put_aside_minor": 375,
            "due": { "on": "2027-03-14", "until": "2027-03-14" },
        })
    );
    assert_eq!(month["items"][1]["due_on"], "2026-12-11");
    assert_eq!(month["items"][1]["rhythm"]["until"], "2026-12-25");
    // In the order of the plan; too early in the month to point any out.
    let coming = month["coming_next"].as_array().unwrap();
    let coming: Vec<&Value> = coming.iter().map(|one| &one["id"]).collect();
    assert_eq!(coming, [&json!(barber), &json!(dentist)]);
    assert_eq!(month["signals"]["coming_up"], json!([]));
    let late = alex.get("/api/month?today=2026-12-22").await;
    assert_eq!(late["month"]["signals"]["coming_up"], json!([dentist]));

    // A payment of it, and the next window counts from there.
    let paid = alex.book(&account, "2026-12-16", -2_200, "Barber").await;
    let link = format!("/api/transactions/{paid}/plan-item");
    alex.put(&link, json!({ "plan_item_id": barber })).await;
    let outlook = format!("/api/plan-items/outlook?{TODAY}");
    let ahead = alex.get(&outlook).await;
    assert_eq!(ahead["months"].as_array().unwrap().len(), 12);
    assert_eq!(ahead["months"][1]["start"], "2027-01-01");
    assert_eq!(ahead["finished"], json!([]));
    let next = &ahead["items"][1]["next"];
    assert_eq!(
        next["due"],
        json!({ "on": "2027-01-27", "until": "2027-02-10" })
    );
    assert_eq!(next["month"], 1);
    assert_eq!(ahead["items"][1]["last_paid_on"], "2026-12-16");
    assert_eq!(ahead["items"][0]["occurrences"][0]["month"], 3);
    assert_eq!(ahead["items"][0]["parts_minor"][4], 125);

    // Paid early, the one-off leaves the plan and stays in its month.
    let paid = alex.book(&account, "2026-12-17", -8_000, "Dentist").await;
    let link = format!("/api/transactions/{paid}/plan-item");
    alex.put(&link, json!({ "plan_item_id": dentist })).await;
    assert_eq!(alex.get(&outlook).await["finished"], json!([dentist]));
    let month = alex.month().await;
    assert_eq!(month["cascade"]["fixed_minor"], 375 + 2_200 + 8_000);

    // Every month from now on: its part comes back.
    let versions = format!("/api/plan-items/{domain}/versions?{TODAY}");
    let monthly = json!({
        "applies_from": "2026-12-01", "name": "Website domain", "amount_minor": 200,
        "due_day": 14, "active": true,
    });
    alex.put(&versions, json!({ "versions": [monthly] })).await;
    let plan = alex.get("/api/plan-items").await;
    assert_eq!(plan[0]["versions"][0].get("repeat"), None);
    assert_eq!(plan[0]["versions"][0]["due_day"], 14);

    // Nobody else's.
    let theirs = rui.get(&outlook).await;
    assert_eq!(theirs["items"], json!([]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_rhythm_that_makes_no_sense_is_refused(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let on = "2026-12-20";
    let mut wrong: Vec<Value> = [
        json!({ "kind": "every_months", "every": 1, "on": on }),
        json!({ "kind": "every_months", "every": 121, "on": on }),
        json!({ "kind": "every_weeks", "every": 0, "on": on }),
        json!({ "kind": "about_weeks", "every": 8, "to": 6, "on": on }),
    ]
    .into_iter()
    .map(|repeat| repeating("Barber", 2_200, repeat))
    .collect();
    // Nothing to spread over, and nothing that is spent.
    let mut once = repeating("Dentist", 9_000, json!({ "kind": "once", "on": on }));
    once["spread"] = json!(true);
    wrong.push(once);
    let yearly = json!({ "kind": "every_months", "every": 12, "on": on });
    let mut saving = repeating("Deposit", 9_000, yearly);
    saving["type"] = json!("saving");
    saving["spread"] = json!(true);
    wrong.push(saving);
    for body in wrong {
        alex.refused(
            Method::POST,
            &format!("/api/plan-items?{TODAY}"),
            Some(body),
            StatusCode::BAD_REQUEST,
            "repeat_invalid",
        )
        .await;
    }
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
    let voided = alex.book(&account, "2026-12-01", -700, "Kiosk").await;
    alex.delete(&format!("/api/transactions/{voided}")).await;

    assert_eq!(
        rui.get(&format!("/api/month?{TODAY}")).await["month"],
        Value::Null
    );
    for path in [
        "/api/accounts",
        "/api/transactions",
        "/api/transactions?deleted=true",
        "/api/plan-items",
    ] {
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
            format!("/api/transactions/{salary}"),
            Some(booking(&own_account, None)),
        ),
        (
            Method::PUT,
            format!("/api/transactions/{own_tx}"),
            Some(booking(&account, None)),
        ),
        (
            Method::POST,
            format!("/api/transactions/{voided}/restore"),
            None,
        ),
        (
            Method::GET,
            format!("/api/transactions/{salary}/history"),
            None,
        ),
        (Method::DELETE, format!("/api/plan-items/{phone}"), None),
        (
            Method::PUT,
            format!("/api/plan-items/{phone}/versions"),
            Some(json!({ "versions": [
                { "applies_from": "2026-12-01", "name": "x", "amount_minor": 1,
                  "due_day": null, "active": false },
            ] })),
        ),
        (
            Method::POST,
            format!("/api/month/preview?{TODAY}"),
            Some(json!({ "change": "delete_transaction", "id": salary })),
        ),
        (
            Method::POST,
            format!("/api/month/preview?{TODAY}"),
            Some(json!({ "change": "set_flow", "id": salary, "flow": "ignored" })),
        ),
        (
            Method::POST,
            format!("/api/month/preview?{TODAY}"),
            Some(json!({ "change": "link_plan_item", "id": own_tx, "plan_item_id": phone })),
        ),
        (
            Method::POST,
            format!("/api/month/preview?{TODAY}"),
            Some(json!({ "change": "skip_plan_item", "id": phone, "day": "2026-12-01" })),
        ),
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

/// A transaction as the app writes one.
fn by_hand(account: &str, amount_minor: i64, what: &str) -> Value {
    json!({ "account_id": account, "booked_on": "2026-12-10", "amount_minor": amount_minor,
            "description": what, "counterparty_name": null, "plan_item_id": null, "flow": null })
}

/// What happened to a transaction, as `kind amount`.
async fn story(user: &User<'_>, id: &str) -> Vec<String> {
    let history = user.get(&format!("/api/transactions/{id}/history")).await;
    let events = history.as_array().unwrap();
    events
        .iter()
        .map(|event| {
            let amount = &event["transaction"]["amount_minor"];
            format!("{} {amount}", event["kind"].as_str().unwrap())
        })
        .collect()
}

#[sqlx::test(migrations = "../../migrations")]
async fn one_written_by_hand_is_edited_deleted_and_brought_back(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    let food = alex.plan("variable", "Groceries", 40_000, None).await;
    let first = alex
        .add("/api/transactions", by_hand(&account, -850, "Parking"))
        .await;

    let mut changed = by_hand(&account, -650, "Parking");
    changed["plan_item_id"] = json!(food);
    let path = format!("/api/transactions/{first}");
    let (status, edited) = alex.try_to(Method::PUT, &path, Some(changed.clone())).await;
    assert_eq!(status, StatusCode::OK, "{edited}");
    assert_eq!(edited["amount_minor"], -650);
    assert_eq!(edited["plan_item_id"], json!(food));
    let second = edited["id"].as_str().unwrap().to_owned();
    // The one that was replaced is gone for good.
    alex.refused(
        Method::PUT,
        &path,
        Some(changed),
        StatusCode::NOT_FOUND,
        "not_found",
    )
    .await;
    alex.refused(
        Method::POST,
        &format!("{path}/restore"),
        None,
        StatusCode::NOT_FOUND,
        "not_found",
    )
    .await;

    alex.delete(&format!("/api/transactions/{second}")).await;
    assert_eq!(alex.get("/api/transactions").await, json!([]));
    let deleted = alex.get("/api/transactions?deleted=true").await;
    assert_eq!(deleted.as_array().unwrap().len(), 1);
    assert_eq!(deleted[0]["id"], json!(second));
    assert_eq!(deleted[0]["deleted"], true);

    let back = alex
        .add(&format!("/api/transactions/{second}/restore"), Value::Null)
        .await;
    let listed = alex.get("/api/transactions").await;
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["id"], json!(back));
    assert_eq!(listed[0]["plan_item_id"], json!(food));
    assert_eq!(alex.get("/api/transactions?deleted=true").await, json!([]));
    assert_eq!(
        story(&alex, &back).await,
        [
            "written -850",
            "edited -650",
            "deleted -650",
            "restored -650"
        ]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn money_between_own_accounts_counts_nowhere(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    let mut withdrawal = by_hand(&account, 6_000, "Cash withdrawal");
    withdrawal["flow"] = json!("transfer");
    alex.add("/api/transactions", withdrawal.clone()).await;
    assert_eq!(
        alex.get("/api/transactions").await[0]["flow"],
        json!("transfer")
    );
    assert_eq!(alex.month().await["cascade"]["income_minor"], 0);

    withdrawal["flow"] = json!("saving");
    alex.refused(
        Method::POST,
        "/api/transactions",
        Some(withdrawal),
        StatusCode::BAD_REQUEST,
        "flow_derived",
    )
    .await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_account_the_bank_fills_in_is_not_written_by_hand(pool: PgPool) {
    let app = server(pool.clone());
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    assert_eq!(alex.get("/api/accounts").await[0]["by_hand"], true);
    sqlx::query("UPDATE accounts SET by_hand = false")
        .execute(&pool)
        .await
        .unwrap();
    alex.refused(
        Method::POST,
        "/api/transactions",
        Some(by_hand(&account, -850, "Parking")),
        StatusCode::CONFLICT,
        "account_synced",
    )
    .await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_balance_is_optional_and_moves_with_what_is_written(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex
        .add(
            &format!("/api/accounts?{TODAY}"),
            json!({ "name": "Wallet", "kind": "checking", "currency": "EUR",
                    "balance_minor": 5_000 }),
        )
        .await;
    alex.account("EUR").await;

    // The day before was counted already; the day itself was not.
    for (on, amount) in [
        ("2026-12-17", -100),
        ("2026-12-18", -1_000),
        ("2026-12-19", -20),
    ] {
        alex.book(&account, on, amount, "Shop").await;
    }
    let gone = alex.book(&account, "2026-12-18", -700, "Kiosk").await;
    alex.delete(&format!("/api/transactions/{gone}")).await;

    let accounts = alex.get("/api/accounts").await;
    assert_eq!(accounts[0]["balance_minor"], 3_980);
    assert_eq!(accounts[0]["transactions"], 3);
    assert_eq!(accounts[0]["last_booked_on"], "2026-12-19");
    assert_eq!(accounts[1]["balance_minor"], Value::Null);
    assert_eq!(accounts[1]["last_booked_on"], Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_change_is_tried_without_saving_it(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    alex.salaries(&account).await;
    let food = alex.plan("variable", "Groceries", 40_000, None).await;
    let gym = alex.plan("fixed", "Gym", 3_500, Some(18)).await;
    let parking = alex
        .add("/api/transactions", by_hand(&account, -850, "Parking"))
        .await;
    let before = alex.month().await;
    let free = before["cascade"]["free_now_minor"].as_i64().unwrap();

    let version = json!({ "applies_from": "2026-11-27", "name": "Groceries",
                          "amount_minor": 45_000, "due_day": null, "active": true });
    for (change, moved) in [
        (
            json!({ "change": "add_transaction", "transaction": by_hand(&account, -1_000, "x") }),
            -1_000,
        ),
        (
            json!({ "change": "edit_transaction", "id": parking,
                    "transaction": by_hand(&account, -650, "Parking") }),
            200,
        ),
        (
            json!({ "change": "delete_transaction", "id": parking }),
            850,
        ),
        (
            json!({ "change": "add_plan_item", "item": {
                "type": "fixed", "name": "Internet", "amount_minor": 3_990, "due_day": 20,
                "applies_from": "2026-11-27" } }),
            -3_990,
        ),
        (
            json!({ "change": "set_plan_item_versions", "id": food, "versions": [version] }),
            -5_000,
        ),
        (
            json!({ "change": "set_flow", "id": parking, "flow": "ignored" }),
            850,
        ),
        (
            json!({ "change": "link_plan_item", "id": parking, "plan_item_id": food }),
            850,
        ),
        (
            json!({ "change": "link_plan_item", "id": parking, "plan_item_id": null }),
            0,
        ),
        (
            json!({ "change": "skip_plan_item", "id": gym, "day": "2026-12-10" }),
            3_500,
        ),
        (
            json!({ "change": "unskip_plan_item", "id": gym, "day": "2026-12-10" }),
            0,
        ),
    ] {
        let path = format!("/api/month/preview?{TODAY}");
        let (status, tried) = alex.try_to(Method::POST, &path, Some(change.clone())).await;
        assert_eq!(status, StatusCode::OK, "{change}: {tried}");
        assert_eq!(tried["before"]["month"], before, "{change}");
        assert_eq!(
            tried["after"]["month"]["cascade"]["free_now_minor"],
            free + moved,
            "{change}"
        );
    }
    assert_eq!(alex.month().await, before);
    assert_eq!(
        alex.get("/api/plan-items").await[0]["versions"][0]["amount_minor"],
        40_000
    );

    // A preview refuses what saving refuses, and saves nothing either way.
    let path = format!("/api/month/preview?{TODAY}");
    alex.refused(
        Method::POST,
        &path,
        Some(json!({ "change": "set_flow", "id": parking, "flow": "saving" })),
        StatusCode::BAD_REQUEST,
        "flow_derived",
    )
    .await;
    let nobody = "00000000-0000-0000-0000-000000000000";
    for change in [
        json!({ "change": "link_plan_item", "id": parking, "plan_item_id": nobody }),
        json!({ "change": "skip_plan_item", "id": nobody, "day": "2026-12-10" }),
    ] {
        alex.refused(
            Method::POST,
            &path,
            Some(change),
            StatusCode::NOT_FOUND,
            "not_found",
        )
        .await;
    }
    assert_eq!(alex.month().await, before);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_plan_change_replaces_the_later_ones_and_is_taken_back(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex.account("EUR").await;
    let gym = alex.plan("fixed", "Gym", 3_500, Some(18)).await;
    let path = format!("/api/plan-items/{gym}");
    let was = alex.get("/api/plan-items").await[0]["versions"].clone();

    let ended = json!({ "versions": [was[0], {
        "applies_from": "2026-12-01", "name": "Gym", "amount_minor": 3_500,
        "due_day": 18, "active": false }] });
    alex.put(&format!("{path}/versions"), ended).await;
    assert_eq!(alex.month().await["items"], json!([]));
    alex.put(&format!("{path}/versions"), json!({ "versions": was }))
        .await;
    assert_eq!(alex.month().await["items"][0]["name"], "Gym");
    alex.refused(
        Method::PUT,
        &format!("{path}/versions"),
        Some(json!({ "versions": [] })),
        StatusCode::BAD_REQUEST,
        "bad_request",
    )
    .await;

    let mut paid = by_hand(&account, -3_500, "Gym");
    paid["plan_item_id"] = json!(gym);
    alex.add("/api/transactions", paid).await;
    alex.refused(
        Method::DELETE,
        &path,
        None,
        StatusCode::CONFLICT,
        "plan_item_in_use",
    )
    .await;
    let unused = alex.plan("variable", "Pets", 2_000, None).await;
    alex.delete(&format!("/api/plan-items/{unused}")).await;
    assert_eq!(
        alex.get("/api/plan-items").await.as_array().unwrap().len(),
        1
    );
}

/// Imported months from before the plan began can get an item too (issue #136);
/// the ones that had a plan can't.
#[sqlx::test(migrations = "../../migrations")]
async fn an_item_is_extended_to_the_months_before_the_plan(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let account = alex.account("EUR").await;
    for on in ["2026-09-10", "2026-10-10", "2026-11-10", "2026-12-10"] {
        let mut lunch = by_hand(&account, -5_000, "Blue Cafe");
        lunch["booked_on"] = json!(on);
        lunch["category"] = json!("eating_out");
        alex.add("/api/transactions", lunch).await;
    }
    let items = format!("/api/plan-items?{TODAY}");
    let rent = json!({ "type": "fixed", "name": "Rent", "amount_minor": 85_000, "due_day": null,
                       "applies_from": "2026-11-01" });
    let rent = alex.add(&items, rent).await;
    // By hand on the rent, whatever its category.
    let mut by_choice = by_hand(&account, -700, "Lunch with the landlord");
    by_choice["booked_on"] = json!("2026-09-12");
    by_choice["category"] = json!("eating_out");
    by_choice["plan_item_id"] = json!(rent);
    alex.add("/api/transactions", by_choice).await;

    let history = format!("/api/plan-items/history?{TODAY}");
    let before_plan = json!({ "months": [
        { "start": "2026-09-01", "month": "2026-09-01" },
        { "start": "2026-10-01", "month": "2026-10-01" },
    ] });
    assert_eq!(alex.get(&history).await, before_plan);
    assert_eq!(rui.get(&history).await, json!({ "months": [] }));

    let meals = |from: &str| {
        json!({ "type": "variable", "name": "Eating out", "amount_minor": 4_000, "due_day": null,
                "applies_from": "2026-12-01", "categories": ["eating_out"],
                "history_from": from })
    };
    let preview = format!("/api/month/preview?{TODAY}");
    let change = json!({ "change": "add_plan_item", "item": meals("2026-09-01") });
    let (status, tried) = alex.try_to(Method::POST, &preview, Some(change)).await;
    assert_eq!(status, StatusCode::OK, "{tried}");
    let closed = tried["closed"].as_array().unwrap();
    assert_eq!(closed.len(), 2, "{closed:?}");
    assert_eq!(closed[0]["month"], "2026-09-01");
    assert_eq!(closed[0]["before"]["unplanned_minor"], 5_700);
    assert_eq!(closed[0]["after"]["unplanned_minor"], 700);
    assert_eq!(closed[0]["after"]["variable_minor"], 4_000);
    assert_eq!(closed[0]["after"]["overrun_minor"], 1_000);
    for month in closed {
        assert_eq!(
            month["before"]["result_minor"],
            month["after"]["result_minor"]
        );
    }
    let listed = alex.get("/api/plan-items").await;
    assert_eq!(listed.as_array().unwrap().len(), 1, "nothing was saved");

    // November had a plan, December is open, and August has no data.
    for from in ["2026-11-10", "2026-12-01", "2026-08-01"] {
        alex.refused(
            Method::POST,
            &items,
            Some(meals(from)),
            StatusCode::BAD_REQUEST,
            "not_before_plan",
        )
        .await;
    }
    alex.add(&items, meals("2026-09-01")).await;
    let unplanned = async |day: &str| {
        let month = alex.get(&format!("/api/month?{TODAY}&period={day}")).await;
        month["month"]["cascade"]["unplanned_minor"].clone()
    };
    assert_eq!(unplanned("2026-09-15").await, 700);
    assert_eq!(unplanned("2026-10-15").await, 0);
    assert_eq!(unplanned("2026-11-15").await, 5_000);
    assert_eq!(unplanned("2026-12-15").await, 0);
    // The rent can still go there, and be put back as it was.
    assert_eq!(alex.get(&history).await, before_plan);

    let versions = format!("/api/plan-items/{rent}/versions?{TODAY}");
    let was = alex.get("/api/plan-items").await[0]["versions"].clone();
    alex.put(
        &versions,
        json!({ "versions": was, "history_from": "2026-09-01" }),
    )
    .await;
    assert_eq!(unplanned("2026-09-15").await, 0);
    let now = alex.get("/api/plan-items").await[0]["versions"].clone();
    assert_eq!(now[0]["applies_from"], "2026-09-01");
    assert_eq!(now[0]["before_plan"], true);
    assert_eq!(now[1], was[0]);
    alex.put(&versions, json!({ "versions": was })).await;
    assert_eq!(unplanned("2026-09-15").await, 700);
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
    let app = server(pool.clone());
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
    let alex = sign_in(&app, "alex@example.com", "rahvo preview only").await;
    let accounts = alex.get("/api/accounts").await;
    assert_eq!(accounts[0]["by_hand"], false);
    assert_eq!(accounts[1]["name"], "Cash");
    assert_eq!(accounts[1]["balance_minor"], 10_350);
    let deleted = alex.get("/api/transactions?deleted=true").await;
    assert_eq!(deleted.as_array().unwrap().len(), 1);
    assert_eq!(deleted[0]["description"], "Flowers");

    // Two of its envelopes are filled through the category of each payment.
    let listed = alex.get("/api/transactions").await;
    let listed = listed.as_array().unwrap();
    let lunch = listed
        .iter()
        .find(|tx| tx["category"] == "eating_out")
        .unwrap();
    assert_eq!(lunch["plan_item_id"], Value::Null);
    assert!(lunch["category_item_id"].is_string());
    let withdrawal = listed
        .iter()
        .find(|tx| tx["idle_category"] == "shopping")
        .unwrap();
    assert_eq!(withdrawal["flow"], "transfer");
    let categories = alex.get("/api/categories").await;
    let own = |name: &str| {
        let all = categories.as_array().unwrap();
        all.iter().find(|one| one["name"] == name).unwrap().clone()
    };
    assert_eq!(own("Pets")["in_use"], false);
    assert_eq!(own("Snacks")["merged_into"], "eating_out");
    // Each state of a bank connection.
    let connection = async |who: &str| {
        let user = sign_in(&app, &format!("{who}@example.com"), "rahvo preview only").await;
        user.get("/api/connections").await[0].clone()
    };
    assert_eq!(connection("alex").await["warning"], false);
    let ending = connection("over").await;
    assert_eq!(ending["status"], "expiring");
    assert_eq!(ending["warning"], true);
    let ended = connection("late").await;
    assert_eq!(ended["status"], "expired");
    assert!(ended["stopped_at"].is_string());

    let over = view("over").await;
    assert_eq!(over["cascade"]["free_now_minor"], -11_350);
    assert_eq!(over["signals"]["heavier"]["so_far_minor"], 33_610);
    assert_eq!(over["signals"]["heavier"]["usual_minor"], 15_000);

    // His plan began two months ago; four months were imported before it.
    let hugo = sign_in(&app, "history@example.com", "rahvo preview only").await;
    let history = hugo
        .get(&format!("/api/plan-items/history?today={today}"))
        .await;
    assert_eq!(history["months"].as_array().unwrap().len(), 4);

    let late = view("late").await;
    assert_eq!(late["period"]["expected"]["late"], true);
    // Home insurance, which has no due day: its usual day comes from its payments.
    let missing = late["signals"]["missing"].as_array().unwrap();
    assert_eq!(missing.len(), 1);
    let insurance = late["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == missing[0])
        .unwrap();
    assert_eq!(insurance["name"], "Home insurance");
    assert_eq!(insurance["status"], "missing");
    assert!(insurance["due_on"].is_string());

    let calendar = view("calendar").await;
    assert_eq!(calendar["period"]["ending"], "calendar_month");
    assert_eq!(calendar["signals"]["suggestion"]["payer"], "Northwind Ltd");
    assert_eq!(calendar["gaps"][0]["account"], "Savings account");

    // The items that don't come every month, as in their design.
    let rita = view("recurring").await;
    let named = |name: &str| {
        let items = rita["items"].as_array().unwrap();
        items.iter().find(|one| one["name"] == name).unwrap()
    };
    let part = |name: &str| named(name)["rhythm"]["part"].clone();
    assert_eq!(named("Car insurance")["status"], "put_aside");
    assert_eq!(part("Car insurance")["amount_minor"], 3_500);
    assert_eq!(part("Car insurance")["put_aside_minor"], 38_500);
    assert_eq!(part("Website domain")["put_aside_minor"], 1_125);
    assert_eq!(named("Barber")["status"], "paid");
    assert_eq!(named("Dentist")["status"], "due");
    assert_eq!(rita["signals"]["missing"], json!([named("Vet")["id"]]));
    assert_eq!(
        rita["signals"]["coming_up"],
        json!([named("Car insurance")["id"]])
    );
    assert_eq!(rita["coming_next"][0]["put_aside_minor"], 38_500);

    // What repeats and is in no plan item, as in their design.
    let sofia = sign_in(&app, "suggest@example.com", "rahvo preview only").await;
    let asked = sofia.get("/api/review").await;
    let asked: Vec<(&str, &Value)> = asked
        .as_array()
        .unwrap()
        .iter()
        .map(|one| (one["name"].as_str().unwrap(), &one["repeat"]["kind"]))
        .collect();
    assert_eq!(
        asked,
        [
            ("Neighbourhood Barber", &json!("about_weeks")),
            ("Example Cloud", &Value::Null),
            ("Example Web Registry", &json!("every_months")),
        ]
    );

    // Nobody asked: the server does it on its own, for each of the 21 users.
    assert_eq!(
        rahvo_api::transfers::recompute_stale(&pool).await.unwrap(),
        21
    );

    // Uma signed up and hasn't confirmed her email: Rahvo waits for the code.
    let uma = sign_in(&app, "unconfirmed@example.com", "rahvo preview only").await;
    let (status, body) = uma
        .try_to(Method::GET, &format!("/api/month?today={today}"), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "email_unconfirmed");
    let invest = view("invest").await;
    // €150.00 put in, €230.00 taken out to spend; the €60.00 that went to the jar
    // is still saved, and the untracked account counts in nothing.
    assert_eq!(invest["cascade"]["taken_from_savings_minor"], 23_000);
    assert_eq!(invest["cascade"]["saving_minor"], -8_000);
    assert_eq!(invest["cascade"]["income_minor"], 245_000);
    assert_eq!(invest["cascade"]["unplanned_minor"], 240_000);
    assert_eq!(invest["left_invested"][0]["account"], "Trading 212 ISA");
    let ivy = sign_in(&app, "invest@example.com", "rahvo preview only").await;
    let accounts = ivy.get("/api/accounts").await;
    let isa = accounts
        .as_array()
        .unwrap()
        .iter()
        .find(|account| account["name"] == "Trading 212 ISA")
        .unwrap();
    let path = format!("/api/investments/{}", isa["id"].as_str().unwrap());
    let shown = ivy.get(&path).await;
    let check = &shown["cash_check"];
    let since: i64 = check["since"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| change["amount_minor"].as_i64().unwrap())
        .sum();
    assert_eq!(check["off_minor"], -310);
    assert_eq!(
        check["matched"]["cash_minor"].as_i64().unwrap() + since,
        check["reported_minor"].as_i64().unwrap() + 310
    );
    let worth = &shown["worth"];
    let held: i64 = shown["holdings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|holding| holding["value_minor"].as_i64().unwrap())
        .sum();
    assert_eq!(worth["invested_minor"], held);
    assert_eq!(
        worth["total_minor"].as_i64().unwrap(),
        held + worth["cash_minor"].as_i64().unwrap()
    );
    let weeks = shown["over_time"].as_array().unwrap();
    assert_eq!(weeks.len(), 52);
    assert!(weeks.iter().any(|week| week["worth_minor"].is_null()));

    let transfers = view("transfers").await;
    assert_eq!(transfers["cascade"]["income_minor"], 263_500);
    assert_eq!(transfers["cascade"]["saving_minor"], 3_000);
    assert_eq!(transfers["cascade"]["unplanned_minor"], 51_930);
    assert_eq!(transfers["cascade"]["free_now_minor"], 208_570);
    // Until she says that PoupeUp is hers, it is money spent and received.
    let poupeup = view("poupeup").await;
    assert_eq!(poupeup["cascade"]["income_minor"], 252_500);
    assert_eq!(poupeup["cascade"]["unplanned_minor"], 48_740);
    assert_eq!(poupeup["cascade"]["carried_minor"], 0);
    // Said with a rule each way, what PoupeUp gave back beyond what it took is
    // taken from savings: last month still ends even (issue #123).
    let paula = sign_in(&app, "poupeup@example.com", "rahvo preview only").await;
    let accounts = paula.get("/api/accounts").await;
    let id = |name: &str| {
        let mut all = accounts.as_array().unwrap().iter();
        all.find(|one| one["name"] == name).unwrap()["id"].clone()
    };
    for (way, text) in [("out", "TRF P PoupeUp*"), ("in", "TRF DE PoupeUp*")] {
        let rule = json!({
            "account_id": id("Current"), "way": way, "counterparty_iban": null,
            "description": text, "to_account_id": id("PoupeUp"),
        });
        let (status, body) = paula.try_to(Method::POST, "/api/rules", Some(rule)).await;
        assert!(status.is_success(), "{body}");
    }
    let said = view("poupeup").await;
    assert_eq!(said["cascade"]["carried_minor"], 0);
    assert_eq!(said["cascade"]["saving_minor"], 32_500);
    assert_eq!(said["cascade"]["taken_from_savings_minor"], 7_500);
    let before: String = sqlx::query_scalar("SELECT (current_date - 39)::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    let last = paula.get(&format!("/api/month?today={before}")).await;
    assert_eq!(
        last["month"]["cascade"]["taken_from_savings_minor"],
        150_000
    );
    assert_eq!(last["month"]["cascade"]["saving_minor"], -70_000);
    assert_eq!(last["month"]["cascade"]["free_now_minor"], 0);
    let tess = sign_in(&app, "transfers@example.com", "rahvo preview only").await;
    let mut matched: Vec<(String, String, u64)> = tess
        .get("/api/transactions")
        .await
        .as_array()
        .unwrap()
        .iter()
        .filter(|tx| !tx["transfer"].is_null())
        .map(|tx| {
            (
                tx["description"].as_str().unwrap().to_owned(),
                tx["flow"].as_str().unwrap().to_owned(),
                tx["transfer"]["confidence_pct"].as_u64().unwrap(),
            )
        })
        .collect();
    matched.sort();
    let row = |text: &str, flow: &str, pct| (text.to_owned(), flow.to_owned(), pct);
    assert_eq!(
        matched,
        [
            row("Converted from EUR", "transfer", 100),
            row("Converted to BRL", "transfer", 100),
            row("From Main", "transfer", 100),
            row("From Wallet EUR", "saving", 100),
            row("To Caixa", "transfer", 95),
            row("To Everyday", "transfer", 90),
            row("To Everyday", "transfer", 100),
            row("To Jar", "saving", 100),
        ]
    );
    // One question of each kind, the newest money first.
    let asked = tess.get("/api/review").await;
    let asked: Vec<(&str, bool)> = asked
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            let ambiguous = item["ambiguous"].as_bool().unwrap_or(false);
            (item["question"].as_str().unwrap(), ambiguous)
        })
        .collect();
    assert_eq!(
        asked,
        [
            ("pair", true),
            ("pair", false),
            ("own_account", false),
            ("pair", false),
            ("not_arrived", false),
        ]
    );
    // Alex's month is the same after matching, and after categorising.
    assert_eq!(view("alex").await["cascade"], normal["cascade"]);
    let rules = alex
        .get(&format!("/api/category-rules?today={today}"))
        .await;
    let rules: Vec<(&str, bool, bool)> = rules
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| {
            let category = rule["category"].as_str().unwrap();
            (
                if category.len() == 36 {
                    "own"
                } else {
                    category
                },
                rule["transactions"].as_u64().unwrap() > 0,
                rule["overtaken"].as_u64().unwrap() > 0,
            )
        })
        .collect();
    assert_eq!(
        rules,
        [
            ("public_transport", true, false),
            ("utilities", false, true),
            ("gifts", true, false),
            ("own", true, false),
            ("leisure", false, false),
        ]
    );
    let categories = alex.get("/api/categories").await;
    let hobbies = categories
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["name"] == "Hobbies")
        .unwrap();
    assert_eq!(hobbies["transactions"], 1);
    assert_eq!(hobbies["rules"], 1);
    let listed = alex.get("/api/transactions").await;
    let phone = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|tx| tx["counterparty_name"] == "Example Mobile")
        .unwrap();
    assert_eq!(phone["suggestion"]["accepted"], true);
    assert_eq!(phone["category"], "phone_internet");
    let mut groups: Vec<(String, usize, Value)> = alex
        .get("/api/review/categories")
        .await
        .as_array()
        .unwrap()
        .iter()
        .map(|group| {
            let asked = group["transactions"].as_array().unwrap();
            (
                asked[0]["description"].as_str().unwrap().to_owned(),
                asked.len(),
                group["suggestion"]["category"].clone(),
            )
        })
        .collect();
    groups[1..].sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        groups,
        [
            ("Weekend trip".to_owned(), 5, Value::Null),
            ("Bookshop".to_owned(), 1, Value::Null),
            ("Parking".to_owned(), 1, Value::Null),
            ("Pharmacy".to_owned(), 1, json!("health")),
        ]
    );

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

    // Every state of a card's statement, and none of them changes the month:
    // what was bought counted when it was bought, and nothing else does.
    let cards = async |who: &str| {
        let month = view(who).await;
        let cards: Vec<(String, String, i64, bool)> = month["signals"]["cards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|card| {
                let statement = &card["statement"];
                (
                    card["name"].as_str().unwrap().to_owned(),
                    statement["status"].as_str().unwrap().to_owned(),
                    statement["left_minor"].as_i64().unwrap(),
                    statement["rolls_over"].as_bool().unwrap(),
                )
            })
            .collect();
        (cards, month["cascade"]["free_now_minor"].clone())
    };
    let card =
        |name: &str, status: &str, left, rolls| (name.to_owned(), status.to_owned(), left, rolls);
    assert_eq!(
        cards("cards").await,
        (
            vec![
                card("Gold card", "due", 11_435, false),
                card("Store card", "open", 6_400, false),
            ],
            json!(16_210)
        )
    );
    assert_eq!(
        cards("revolving").await,
        (
            vec![card("Gold card", "partly_paid", 15_000, true)],
            json!(25_450)
        )
    );
    let (overdue, _) = cards("overdue").await;
    assert_eq!(
        overdue,
        [
            card("Gold card", "overdue", 41_200, false),
            card("Store card", "overdue", 7_500, false),
        ]
    );

    // Purchases in instalments: this month's on Fixed, the next one's committed.
    let ines = sign_in(&app, "instalments@example.com", "rahvo preview only").await;
    let month = view("instalments").await;
    assert_eq!(month["cascade"]["instalments_minor"], 26_000);
    let mut counted: Vec<(&str, u64)> = month["instalments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["name"].as_str().unwrap(),
                one["number"].as_u64().unwrap(),
            )
        })
        .collect();
    counted.sort_unstable();
    assert_eq!(counted, [("Laptop", 3), ("ONLINE COURSE", 2), ("Sofa", 1)]);
    assert_eq!(
        month["committed_next"],
        json!({ "count": 3, "amount_minor": 26_000 })
    );
    let signals = &month["signals"]["cards"];
    assert_eq!(signals[0]["statement"]["status"], "due");
    assert_eq!(signals[0]["statement"]["left_minor"], 17_000);
    let asked = ines.get("/api/review").await;
    let mut asked: Vec<&str> = asked
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["question"].as_str().unwrap())
        .collect();
    asked.sort_unstable();
    assert_eq!(asked, ["card_payment", "instalments"]);
    // The payments of the statements before were found, and say why.
    let listed = ines.get("/api/transactions").await;
    let paid: Vec<&Value> = listed
        .as_array()
        .unwrap()
        .iter()
        .filter(|tx| tx["description"] == "LIQUIDACAO CARTAO CREDITO")
        .collect();
    assert_eq!(paid.len(), 3);
    for tx in paid {
        assert_eq!(tx["transfer"]["confidence_pct"], 95);
        let path = format!("/api/transactions/{}/transfer", tx["id"].as_str().unwrap());
        let why = ines.get(&path).await;
        assert_eq!(why["reasons"].as_array().unwrap().len(), 4, "{why}");
        let total = why["statement"]["total_minor"].as_i64().unwrap();
        assert_eq!(total, -tx["amount_minor"].as_i64().unwrap());
    }

    // Fixed payments with interest: the statement is what the bank asked for, so
    // it is paid and nothing goes on to the next one.
    let iris = sign_in(&app, "interest@example.com", "rahvo preview only").await;
    assert_eq!(iris.get("/api/review").await, json!([]));
    let month = view("interest").await;
    assert_eq!(month["cascade"]["instalments_minor"], 41_705);
    let accounts = iris.get("/api/accounts").await;
    let gold = accounts
        .as_array()
        .unwrap()
        .iter()
        .find(|account| account["name"] == "Gold card")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let card = iris.get(&format!("/api/cards/{gold}?today={today}")).await;
    let [open, closed] = [&card["statements"][0], &card["statements"][1]];
    assert_eq!(closed["status"], "paid", "{closed}");
    assert_eq!(closed["total_minor"], 43_878);
    assert_eq!(closed["left_minor"], 0);
    assert_eq!(
        closed["purchases"], 4,
        "the taxes charged once and the bakery"
    );
    assert_eq!(open["carried_minor"], 0);
    // What is left of the purchases, and the interest of the open statement only.
    assert_eq!(
        card["owed"],
        json!({ "total_minor": 156_060, "closed_minor": 0, "open_minor": 114_705,
                "to_come_minor": 41_355 })
    );

    // A bank that says nothing is owed, with three instalments still to pay.
    let owed = ines.get(&format!("/api/cards?today={today}")).await;
    assert_eq!(
        owed[1]["owed"],
        json!({ "total_minor": 36_000, "closed_minor": 0, "open_minor": 12_000,
                "to_come_minor": 24_000 })
    );

    // With no card account, its payment is an expense and nothing is asked.
    let nadia = sign_in(&app, "nocard@example.com", "rahvo preview only").await;
    assert_eq!(nadia.get("/api/review").await, json!([]));
    assert_eq!(
        view("nocard").await["cascade"]["unplanned_minor"].as_i64(),
        Some(21_000)
    );

    // A salary her bank names no payer for is suggested by its description.
    let vera = view("vencimento").await;
    let suggestion = &vera["signals"]["suggestion"];
    assert_eq!(suggestion["payer"], "PAGAMENTO DE VENCIMENTO", "{vera}");
    assert_eq!(suggestion["account"], "Current account");
}
