//! Analytics, against Postgres (see `db.rs` for `DATABASE_URL`). The rules are
//! tested in `rahvo-domain`; here, what is read and named, the accounts looked
//! at, and that no one sees another user's money.

mod common;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use common::{assert_error, call};
use rahvo_api::{AppState, app};
use serde_json::{Value, json};
use sqlx::PgPool;

const SPENDING: &str = "/api/analytics/spending?today=2026-12-18";

struct User<'a> {
    app: &'a Router,
    cookie: String,
}

impl User<'_> {
    async fn get(&self, path: &str) -> (StatusCode, Value) {
        let answer = call(self.app, Method::GET, path, Some(&self.cookie), None).await;
        (answer.status, answer.body)
    }

    async fn add(&self, path: &str, body: Value) -> String {
        let answer = call(self.app, Method::POST, path, Some(&self.cookie), Some(body)).await;
        assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
        answer.body["id"].as_str().unwrap().to_owned()
    }

    async fn account(&self, name: &str, kind: &str, currency: &str) -> String {
        let body = json!({ "name": name, "kind": kind, "currency": currency });
        self.add("/api/accounts", body).await
    }

    async fn book(&self, account: &str, on: &str, amount: i64, who: &str, category: Option<&str>) {
        let body = json!({
            "account_id": account, "booked_on": on, "amount_minor": amount, "description": who,
            "counterparty_name": who, "plan_item_id": null, "flow": null, "category": category,
        });
        self.add("/api/transactions", body).await;
    }

    /// `trends` or `projection`.
    async fn analytics(&self, what: &str, query: &str) -> Value {
        let path = format!("/api/analytics/{what}?today=2026-12-18{query}");
        let (status, body) = self.get(&path).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        body
    }

    async fn spending(&self, query: &str) -> Value {
        let (status, body) = self.get(&format!("{SPENDING}{query}")).await;
        assert_eq!(status, StatusCode::OK, "{query}: {body}");
        body["spending"].clone()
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
    assert!(answer.status.is_success(), "{email}: {}", answer.body);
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

fn category<'a>(spending: &'a Value, id: Option<&str>) -> &'a Value {
    spending["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|found| found["category"].as_str() == id)
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn there_is_nothing_without_data(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let (status, body) = alex.get(SPENDING).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({ "today": "2026-12-18", "currency": "EUR", "spending": null })
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_period_says_where_its_money_went(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let main = alex.account("Main", "checking", "EUR").await;
    alex.book(&main, "2026-11-20", -4_000, "Old Shop", None)
        .await;
    alex.book(&main, "2026-12-01", 180_000, "Northwind Ltd", None)
        .await;
    alex.book(&main, "2026-12-02", -70_000, "Example Homes", Some("rent"))
        .await;
    for (place, who) in ["A", "B", "C", "D", "E", "F", "G"].iter().enumerate() {
        let amount = -1_000 * i64::try_from(place + 1).unwrap();
        alex.book(&main, "2026-12-03", amount, who, Some("groceries"))
            .await;
    }
    alex.book(&main, "2026-12-04", -500, "g", Some("groceries"))
        .await;
    alex.book(&main, "2026-12-07", -320, "Parking", None).await;

    let december = alex.spending("&language=pt-BR").await;
    assert_eq!(december["came_in_minor"], 180_000);
    assert_eq!(december["main_income_minor"], 0);
    assert_eq!(december["spent_minor"], 98_820);
    assert_eq!(december["left_minor"], 81_180);
    assert_eq!(december["partial"], false);
    assert_eq!(december["usual_minor"], Value::Null);
    assert_eq!(december["usual_needs"], 3);
    assert_eq!(december["period"]["day"], 18);
    assert_eq!(december["next"], Value::Null);
    assert_eq!(december["previous"]["start"], "2026-11-01");
    assert_eq!(december["periods"].as_array().unwrap().len(), 2);
    assert_eq!(december["recent"][0]["partial"], true);

    let housing = &december["categories"][0];
    assert_eq!(housing["category"], "housing");
    assert_eq!(housing["name"], "Moradia");
    assert_eq!(
        housing["parts"],
        json!([{ "category": "rent", "name": "Aluguel", "own": false, "spent_minor": 70_000 }])
    );
    let groceries = category(&december, Some("groceries"));
    assert_eq!(groceries["spent_minor"], 28_500);
    let largest = groceries["counterparties"].as_array().unwrap();
    assert_eq!(largest.len(), 5);
    assert_eq!(largest[0], json!({ "name": "G", "amount_minor": 7_500 }));
    assert_eq!(groceries["others_minor"], 3_000);
    assert_eq!(groceries["recent_minor"], json!([0, 28_500]));
    let none = category(&december, None);
    assert_eq!(none["name"], Value::Null);
    assert_eq!(none["transactions"][0]["name"], "Parking");
    assert_eq!(none["others_minor"], Value::Null);

    let november = alex.spending("&from=2026-11-10").await;
    assert_eq!(november["period"]["ending"], "closed");
    assert_eq!(november["partial"], true);
    assert_eq!(november["spent_minor"], 4_000);
    assert_eq!(november["next"]["start"], "2026-12-01");
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_the_chosen_accounts_count_and_other_currencies_are_listed(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let main = alex.account("Main", "checking", "EUR").await;
    let cash = alex.account("Cash", "checking", "EUR").await;
    let reais = alex.account("Reais", "checking", "BRL").await;
    alex.book(&main, "2026-12-01", -1_000, "Shop", None).await;
    alex.book(&main, "2026-12-02", -1_000, "Shop", None).await;
    alex.book(&cash, "2026-12-03", -250, "Cafe", None).await;
    alex.book(&reais, "2026-12-04", -30_000, "Gift", None).await;

    let all = alex.spending("").await;
    assert_eq!(all["spent_minor"], 2_250);
    assert_eq!(all["left_out"][0]["currency"], "BRL");
    assert_eq!(all["left_out"][0]["amount_minor"], -30_000);
    assert_eq!(all["left_out"][0]["transactions"][0]["account"], "Reais");

    let one = alex.spending(&format!("&account={cash}")).await;
    assert_eq!(one["spent_minor"], 250);
    assert_eq!(one["left_out"], json!([]));
    let two = alex
        .spending(&format!("&account={cash}&account={reais}"))
        .await;
    assert_eq!(two["spent_minor"], 250);
    assert_eq!(two["left_out"].as_array().unwrap().len(), 1);

    // Another user sees nothing of it, nor may name the account.
    assert_eq!(rui.spending("").await, Value::Null);
    let (status, body) = rui.get(&format!("{SPENDING}&account={cash}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&body, "not_found");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_question_that_makes_no_sense_is_refused(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let main = alex.account("Main", "checking", "EUR").await;
    alex.book(&main, "2026-12-01", -1_000, "Shop", None).await;
    alex.book(&main, "2026-11-01", -1_000, "Shop", None).await;
    let backwards = "&from=2026-12-01&to=2026-11-01";
    for query in ["&from=yesterday", "&to=today", "&account=main", backwards] {
        let (status, body) = alex.get(&format!("{SPENDING}{query}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
        assert_error(&body, "bad_request");
    }
    for query in ["&from=2020-01-01", "&from=2026-12-01&to=2020-01-01"] {
        let (status, body) = alex.get(&format!("{SPENDING}{query}")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_error(&body, "not_found");
    }
    for what in ["spending", "trends", "projection"] {
        let path = format!("/api/analytics/{what}");
        let answer = call(&app, Method::GET, &path, None, None).await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{what}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn periods_add_up_and_make_a_trend(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let main = alex.account("Main", "checking", "EUR").await;
    let cash = alex.account("Cash", "checking", "EUR").await;
    let reais = alex.account("Reais", "checking", "BRL").await;
    for (on, amount) in [
        ("2026-09-01", -10_000),
        ("2026-10-01", -20_000),
        ("2026-11-01", -30_000),
        ("2026-12-01", -90_000),
    ] {
        alex.book(&main, on, amount, "Shop", Some("groceries"))
            .await;
        alex.book(&cash, on, -100, "Cafe", None).await;
        alex.book(&reais, on, -500, "Loja", None).await;
    }

    let added = alex.spending("&from=2026-11-15&to=2026-12-18").await;
    assert_eq!(added["spent_minor"], 120_200);
    assert_eq!(
        added["added"],
        json!([
            { "start": "2026-11-01", "month": "2026-11-01" },
            { "start": "2026-12-01", "month": "2026-12-01" }
        ])
    );
    assert_eq!(added["period"]["start"], "2026-12-01");
    assert_eq!(added["previous"], Value::Null);
    assert_eq!(added["usual_minor"], Value::Null);
    assert_eq!(added["usual_needs"], 0);
    assert_eq!(added["left_out"][0]["amount_minor"], -1_000);
    let groceries = category(&added, Some("groceries"));
    assert_eq!(groceries["above_usual"], false);
    assert_eq!(groceries["transactions"].as_array().unwrap().len(), 2);
    assert_eq!(alex.spending("").await["added"], json!([]));

    let trends = alex.analytics("trends", "&language=pt-BR").await;
    let spent: Vec<&Value> = trends["periods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|period| &period["lines"]["spent_minor"])
        .collect();
    assert_eq!(spent, [10_100, 20_100, 30_100, 90_100]);
    assert_eq!(trends["periods"][3]["open"], true);
    assert_eq!(trends["periods"][3]["lines"]["left_minor"], -90_100);
    assert_eq!(trends["usual_minor"], 20_100);
    assert_eq!(trends["categories"][0]["name"], "Mercado");
    assert_eq!(
        trends["categories"][0]["periods"][3],
        json!({ "spent_minor": 90_000, "above_usual": true })
    );
    assert_eq!(trends["categories"][1]["category"], Value::Null);

    let one = alex.analytics("trends", &format!("&account={cash}")).await;
    assert_eq!(one["periods"][0]["lines"]["spent_minor"], 100);
    assert_eq!(one["categories"].as_array().unwrap().len(), 1);

    let empty = rui.analytics("trends", "").await;
    assert_eq!(empty["periods"], json!([]));
    let path = format!("/api/analytics/trends?account={cash}");
    assert_eq!(rui.get(&path).await.0, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_open_period_and_its_year_are_projected(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let main = alex.account("Main", "checking", "EUR").await;
    alex.book(&main, "2026-11-01", -5_000, "Shop", None).await;
    alex.book(&main, "2026-12-01", 100_000, "Sale", None).await;
    alex.book(&main, "2026-12-02", -18_000, "Shop", None).await;

    let found = alex.analytics("projection", "").await["projection"].clone();
    assert_eq!(found["period"]["day"], 18);
    let close = &found["close"];
    assert_eq!(close["method"], "pace");
    // 180.00 ÷ 18 days × 13 days left.
    assert_eq!(close["unplanned_to_come_minor"], 13_000);
    assert_eq!(close["spent_minor"], 31_000);
    let year = &found["year"];
    assert_eq!((&year["year"], &year["started"]), (&json!(2026), &json!(2)));
    assert_eq!(year["so_far"]["spent_minor"], 23_000);
    assert_eq!(year["projected"]["spent_minor"], 36_000);
    assert_eq!(year["projected"]["left_minor"], 64_000);

    let path = "/api/analytics/projection?today=2026-12-04";
    let early = alex.get(path).await.1["projection"].clone();
    assert_eq!(early["close"], Value::Null);
    assert_eq!(early["from_day"], 5);
    assert_eq!(early["year"]["projected"], Value::Null);

    let empty = rui.analytics("projection", "").await;
    assert_eq!(empty["projection"], Value::Null);
}

/// What the preview's users see, whatever the day.
#[sqlx::test(migrations = "../../migrations")]
async fn the_preview_has_analytics_to_show(pool: PgPool) {
    let seed = include_str!("../../../deploy/preview/seed.sql");
    sqlx::raw_sql(seed).execute(&pool).await.unwrap();
    // Its transfers, rules and suggestions, as the server works them out on its own.
    let users = rahvo_api::transfers::recompute_stale(&pool).await.unwrap();
    assert!(users > 0);
    let today: String = sqlx::query_scalar("SELECT current_date::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    let app = server(pool.clone());
    let view = async |who: &str| {
        let user = sign_in(&app, &format!("{who}@example.com"), "rahvo preview only").await;
        let (status, body) = user
            .get(&format!("/api/analytics/spending?today={today}"))
            .await;
        assert_eq!(status, StatusCode::OK, "{who}: {body}");
        body["spending"].clone()
    };

    let alex = view("alex").await;
    assert_eq!(alex["period"]["day"], 22);
    assert_eq!(alex["came_in_minor"], 249_500);
    assert_eq!(alex["main_income_minor"], 245_000);
    assert_eq!(alex["kept"][0]["name"], "Wise Jar");
    assert!(alex["usual_minor"].is_number());
    assert_eq!(alex["categories"][0]["category"], "housing");
    let none = category(&alex, None);
    // The pharmacy is only suggested, not surely enough to count.
    let names: Vec<_> = none["transactions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tx| tx["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Pharmacy", "Bookshop", "Parking"]);

    let projected = async |who: &str| {
        let user = sign_in(&app, &format!("{who}@example.com"), "rahvo preview only").await;
        let path = format!("/api/analytics/projection?today={today}");
        user.get(&path).await.1["projection"].clone()
    };
    let close = projected("alex").await["close"].clone();
    assert_eq!(close["method"], "usual");
    assert_eq!(close["free_now_minor"], 11_270);
    assert_eq!(projected("late").await["close"]["method"], "no_end_date");
    assert_eq!(projected("close").await["close"], Value::Null);

    let late = view("late").await;
    assert_eq!(late["period"]["expected"]["late"], true);
    let tess = view("transfers").await;
    assert_eq!(tess["left_out"].as_array().unwrap().len(), 1);

    // As the month's Saving: €150.00 put in and €230.00 taken out to spend.
    let ivy = view("invest").await;
    assert_eq!(ivy["kept_minor"], -8_000);
    assert_eq!(
        ivy["kept"],
        json!([{ "name": "Trading 212 ISA", "amount_minor": -8_000 }])
    );
    let kept = ivy["kept_transactions"].as_array().unwrap();
    let amounts: Vec<_> = kept.iter().map(|tx| &tx["amount_minor"]).collect();
    assert_eq!(amounts, [-15_000, 23_000]);
    // Both count on the account they left and arrived on, not at Trading 212.
    let ivy = sign_in(&app, "invest@example.com", "rahvo preview only").await;
    let (_, accounts) = ivy.get("/api/accounts").await;
    for (name, minor) in [("Main", -8_000), ("Trading 212 ISA", 0)] {
        let accounts = accounts.as_array().unwrap();
        let account = accounts.iter().find(|a| a["name"] == name).unwrap();
        let id = account["id"].as_str().unwrap();
        let path = format!("/api/analytics/spending?today={today}&account={id}");
        let (_, body) = ivy.get(&path).await;
        assert_eq!(body["spending"]["kept_minor"], minor, "{name}");
    }
}
