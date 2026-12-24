//! Credit cards (spec 07), against Postgres (see `db.rs` for `DATABASE_URL`).
//! The rules are tested in `rahvo-domain`; here, what is read and stored, what
//! the month makes of a card, and that no one sees another user's.

mod common;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use common::{assert_error, call};
use rahvo_api::{AppState, app};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

struct User<'a> {
    app: &'a Router,
    cookie: String,
}

impl User<'_> {
    async fn send(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let answer = call(self.app, method, path, Some(&self.cookie), body).await;
        (answer.status, answer.body)
    }

    async fn get(&self, path: &str) -> Value {
        let (status, body) = self.send(Method::GET, path, None).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        body
    }

    async fn add(&self, path: &str, body: Value) -> String {
        let (status, body) = self.send(Method::POST, path, Some(body)).await;
        assert_eq!(status, StatusCode::CREATED, "{path}: {body}");
        body["id"].as_str().unwrap().to_owned()
    }

    async fn refused(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        status: StatusCode,
        code: &str,
    ) {
        let (got, answer) = self.send(method, path, body).await;
        assert_eq!(got, status, "{path}: {answer}");
        assert_error(&answer, code);
    }

    async fn checking(&self) -> String {
        self.add(
            "/api/accounts?today=2026-10-01",
            json!({ "name": "Main", "kind": "checking", "currency": "EUR",
                    "balance_minor": 500_000 }),
        )
        .await
    }

    /// A card that closes on the 27th and is due on the 10th.
    async fn gold(&self, pays_from: Option<&str>) -> String {
        self.add(
            "/api/accounts?today=2026-10-01",
            json!({ "name": "Gold", "kind": "credit_card", "currency": "EUR", "balance_minor": 0,
                    "card": { "credit_limit_minor": 200_000, "closing_day": 27, "due_day": 10,
                              "pays_from": pays_from, "entry": "purchases" } }),
        )
        .await
    }

    async fn write(&self, account: &str, on: &str, amount: i64, who: &str, flow: Value) -> String {
        self.add(
            "/api/transactions",
            json!({ "account_id": account, "booked_on": on, "amount_minor": amount,
                    "description": who, "counterparty_name": null, "plan_item_id": null,
                    "flow": flow }),
        )
        .await
    }

    async fn card(&self, id: &str, today: &str) -> Value {
        self.get(&format!("/api/cards/{id}?today={today}")).await
    }

    async fn month(&self, today: &str) -> Value {
        self.get(&format!("/api/month?today={today}")).await["month"].clone()
    }

    async fn account(&self, id: &str) -> Value {
        let all = self.get("/api/accounts").await;
        let all = all.as_array().unwrap();
        all.iter().find(|one| one["id"] == id).unwrap().clone()
    }
}

/// The admin, and a second user.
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
    assert!(answer.status.is_success(), "{}", answer.body);
    let rui = User {
        app,
        cookie: answer.session_cookie(),
    };
    (alex, rui)
}

fn server(pool: PgPool) -> Router {
    let state = AppState::new(pool);
    state.setup.set("K7QM-4TPA");
    app(state)
}

fn names(lines: &Value) -> Vec<&str> {
    let lines = lines.as_array().unwrap();
    lines.iter().map(|l| l["name"].as_str().unwrap()).collect()
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_card_kept_by_hand_counts_its_purchases_and_not_its_payment(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let main = alex.checking().await;
    let gold = alex.gold(Some(&main)).await;
    let account = alex.account(&gold).await;
    assert_eq!(account["kind"], "credit_card");
    assert_eq!(account["card"]["settings"]["pays_from"], json!(main));
    assert_eq!(account["card"]["settings"]["closing_day"], 27);
    assert_eq!(account["card"]["number_end"], Value::Null);
    assert_eq!(alex.account(&main).await["card"], Value::Null);

    alex.write(&gold, "2026-11-20", -30_000, "Shoes", Value::Null)
        .await;
    alex.write(&gold, "2026-12-02", -12_000, "Dinner", Value::Null)
        .await;
    // Money in on a card is a refund, without anyone saying so.
    alex.write(&gold, "2026-12-05", 2_000, "Shoes back", Value::Null)
        .await;
    let before = alex.month("2026-12-07").await;
    assert_eq!(before["cascade"]["income_minor"], 0);
    assert_eq!(before["cascade"]["unplanned_minor"], 10_000);
    assert_eq!(alex.account(&gold).await["balance_minor"], -40_000);

    // November's statement is due: the month says it already counted.
    let signal = &before["signals"]["cards"][0];
    assert_eq!(signal["name"], "Gold");
    assert_eq!(signal["statement"]["month"], "2026-11-01");
    assert_eq!(signal["statement"]["status"], "due");
    assert_eq!(signal["statement"]["left_minor"], 30_000);
    assert_eq!(signal["statement"]["due_on"], "2026-12-10");

    let paid = json!("transfer");
    alex.write(&main, "2026-12-08", -30_000, "Card", paid.clone())
        .await;
    alex.write(&gold, "2026-12-08", 30_000, "Payment", paid)
        .await;
    let after = alex.month("2026-12-18").await;
    let mut same = before["cascade"].clone();
    // This one a day changes by itself.
    same["per_day_minor"] = after["cascade"]["per_day_minor"].clone();
    assert_eq!(after["cascade"], same);
    assert_eq!(alex.account(&gold).await["balance_minor"], -10_000);

    // Where the money went says the same as the month, of the card alone too.
    for path in [
        "/api/analytics/spending?today=2026-12-18".to_owned(),
        format!("/api/analytics/spending?today=2026-12-18&account={gold}"),
    ] {
        let found = alex.get(&path).await["spending"].clone();
        assert_eq!(found["spent_minor"], 10_000, "{path}");
        assert_eq!(found["came_in_minor"], 0, "{path}");
        assert_eq!(found["kept_minor"], 0, "{path}");
    }

    let card = alex.card(&gold, "2026-12-18").await;
    let shown = &card["shown"];
    assert_eq!(shown["statement"]["status"], "open");
    assert_eq!(shown["statement"]["month"], "2026-12-01");
    assert_eq!(shown["statement"]["purchases"], 1);
    assert_eq!(shown["statement"]["refunds_minor"], 2_000);
    assert_eq!(shown["statement"]["total_minor"], 10_000);
    assert_eq!(names(&shown["lines"]), ["Shoes back", "Dinner"]);
    assert_eq!(card["statements"].as_array().unwrap().len(), 2);
    assert_eq!(card["statements"][1]["status"], "paid");
    let path = format!("/api/cards/{gold}?today=2026-12-18&statement=2026-11-01");
    assert_eq!(
        names(&alex.get(&path).await["shown"]["payments"]),
        ["Payment"]
    );

    // A closed period says nothing of what is owed today.
    let past = alex
        .get("/api/month?today=2026-12-18&period=2026-11-15")
        .await;
    assert_eq!(past["month"]["signals"]["cards"], json!([]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_is_left_unpaid_rolls_over(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let gold = alex.gold(None).await;
    alex.write(&gold, "2026-12-10", -50_000, "Laptop bag", Value::Null)
        .await;
    alex.write(&gold, "2027-01-08", 28_000, "Payment", json!("transfer"))
        .await;
    let signal = async |today: &str| alex.month(today).await["signals"]["cards"][0].clone();
    let before = signal("2027-01-09").await;
    assert_eq!(before["statement"]["status"], "partly_paid");
    assert_eq!(before["statement"]["rolls_over"], false);
    let after = signal("2027-01-11").await;
    assert_eq!(after["statement"]["rolls_over"], true);
    assert_eq!(after["statement"]["left_minor"], 22_000);
    let card = alex.card(&gold, "2027-01-11").await;
    assert_eq!(card["shown"]["statement"]["month"], "2026-12-01");
    assert_eq!(card["statements"][0]["carried_minor"], 22_000);
    // The purchase counted in December, and carrying the debt counts nowhere.
    assert_eq!(
        alex.month("2027-01-11").await["cascade"]["unplanned_minor"],
        0
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn moving_a_closing_date_moves_purchases_and_not_the_month(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let gold = alex.gold(None).await;
    alex.write(&gold, "2026-12-12", -20_000, "Dinner", Value::Null)
        .await;
    alex.write(&gold, "2026-12-28", -1_240, "Pharmacy", Value::Null)
        .await;
    let month = alex.month("2026-12-29").await;
    let closing = format!("/api/cards/{gold}/closings/2026-12-01");
    let monday = json!({ "closes_on": "2026-12-28" });
    let (status, preview) = alex
        .send(
            Method::POST,
            &format!("{closing}/preview?today=2026-12-29"),
            Some(monday.clone()),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["before"]["total_minor"], 20_000);
    assert_eq!(preview["after"]["total_minor"], 21_240);
    assert_eq!(names(&preview["joined"]), ["Pharmacy"]);
    assert_eq!(preview["left"], json!([]));
    let card = alex.card(&gold, "2026-12-29").await;
    assert_eq!(card["shown"]["statement"]["total_minor"], 20_000, "saved");

    let put = format!("{closing}?today=2026-12-29");
    let (status, _) = alex.send(Method::PUT, &put, Some(monday.clone())).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let card = alex.card(&gold, "2026-12-29").await;
    assert_eq!(card["shown"]["statement"]["total_minor"], 21_240);
    assert_eq!(card["shown"]["statement"]["closes_on"], "2026-12-28");
    assert_eq!(
        card["shown"]["statement"]["usually_closes_on"],
        "2026-12-27"
    );
    assert_eq!(
        alex.month("2026-12-29").await["cascade"],
        month["cascade"],
        "a purchase counts on the day it was made"
    );

    for wrong in ["2026-11-27", "2027-01-27", "2027-03-01"] {
        alex.refused(
            Method::PUT,
            &put,
            Some(json!({ "closes_on": wrong })),
            StatusCode::BAD_REQUEST,
            "closing_date_invalid",
        )
        .await;
    }
    let nowhere = format!("/api/cards/{gold}/closings/2020-01-01?today=2026-12-29");
    let missing = StatusCode::NOT_FOUND;
    alex.refused(
        Method::PUT,
        &nowhere,
        Some(monday.clone()),
        missing,
        "not_found",
    )
    .await;

    // To anyone else there is no such card.
    let card = format!("/api/cards/{gold}");
    rui.refused(Method::GET, &card, None, missing, "not_found")
        .await;
    rui.refused(Method::PUT, &put, Some(monday), missing, "not_found")
        .await;
    rui.refused(Method::DELETE, &closing, None, missing, "not_found")
        .await;
    let settings = json!({ "credit_limit_minor": null, "closing_day": 1, "due_day": 1,
                           "pays_from": null });
    rui.refused(Method::PUT, &card, Some(settings), missing, "not_found")
        .await;
    assert_eq!(rui.get("/api/cards").await, json!([]));

    let (status, _) = alex.send(Method::DELETE, &closing, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let card = alex.card(&gold, "2026-12-29").await;
    assert_eq!(card["shown"]["statement"]["total_minor"], 20_000);
    alex.refused(Method::DELETE, &closing, None, missing, "not_found")
        .await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_cards_settings_are_checked(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let main = alex.checking().await;
    let theirs = rui.checking().await;
    let gold = alex.gold(None).await;
    let path = format!("/api/cards/{gold}");
    let settings = |closing: Value, due: Value, payer: Value| {
        json!({ "credit_limit_minor": 100, "closing_day": closing, "due_day": due,
                "pays_from": payer, "entry": "statements", "payer_signal_pct": 35,
                "total_signal_pct": 0 })
    };
    let bad = StatusCode::BAD_REQUEST;
    let gone = StatusCode::NOT_FOUND;
    let none = Value::Null;
    for (body, status, code) in [
        (
            settings(json!(0), json!(1), none.clone()),
            bad,
            "closing_day_invalid",
        ),
        (
            settings(json!(1), json!(32), none.clone()),
            bad,
            "due_day_invalid",
        ),
        (settings(json!(1), json!(1), json!(gold)), gone, "not_found"),
        (
            settings(json!(1), json!(1), json!(theirs)),
            gone,
            "not_found",
        ),
    ] {
        alex.refused(Method::PUT, &path, Some(body), status, code)
            .await;
    }
    alex.refused(
        Method::PUT,
        &format!("/api/cards/{main}"),
        Some(settings(json!(1), json!(1), none.clone())),
        gone,
        "not_found",
    )
    .await;

    let body = settings(json!(31), json!(15), json!(main));
    let (status, account) = alex.send(Method::PUT, &path, Some(body.clone())).await;
    assert_eq!(status, StatusCode::OK, "{account}");
    assert_eq!(account["card"]["settings"], body);

    // Without its days a card has no statements, and is still an account.
    let (status, _) = alex
        .send(
            Method::PUT,
            &path,
            Some(settings(none.clone(), none, main.into())),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let card = alex.card(&gold, "2026-12-18").await;
    assert_eq!(card["shown"], Value::Null);
    assert_eq!(card["statements"], json!([]));
}

/// A card the bank shares: the day of a purchase is not the one it was booked on,
/// and the bank says what the statement is.
#[sqlx::test(migrations = "../../migrations")]
async fn a_synced_purchase_counts_on_the_day_it_was_made(pool: PgPool) {
    let app = server(pool.clone());
    let (alex, _) = two_users(&app).await;
    let gold = alex.gold(None).await;
    for (id, booked, bought, amount) in [
        ("1", "2026-12-28", json!("2026-12-26"), -4_000_i64),
        ("2", "2026-12-28", Value::Null, -1_240),
        // No purchase is made after it is booked, nor a year before.
        ("3", "2026-12-20", json!("2026-12-29"), -100),
        ("4", "2026-12-20", json!("2025-12-20"), -100),
        ("5", "2026-12-20", json!("soon"), -100),
        ("6", "2026-12-20", json!("2026-02-31"), -100),
    ] {
        sqlx::query(
            "INSERT INTO transactions (user_id, account_id, currency, source, provider_tx_id,
                                       booked_on, amount_minor, description, raw)
             SELECT user_id, id, currency, 'import', $2, $3::date, $4, $2, $5
             FROM accounts WHERE id = $1",
        )
        .bind(gold.parse::<Uuid>().unwrap())
        .bind(id)
        .bind(booked)
        .bind(amount)
        .bind(json!({ "transaction": { "transaction_date": bought } }))
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO balance_snapshots (user_id, account_id, source, amount_minor, currency,
                                        reference_date, balance_type, anchor)
         SELECT user_id, id, 'import', -5540, currency, '2026-12-28', 'PRCD', false
         FROM accounts WHERE id = $1",
    )
    .bind(gold.parse::<Uuid>().unwrap())
    .execute(&pool)
    .await
    .unwrap();

    let shown = alex.card(&gold, "2026-12-29").await["shown"].clone();
    assert_eq!(shown["statement"]["total_minor"], 4_400);
    assert_eq!(shown["bank_total_minor"], 5_540);
    assert_eq!(names(&shown["lines"])[0], "1");
    assert_eq!(shown["lines"][0]["on"], "2026-12-26");
    assert_eq!(shown["lines"][0]["booked_on"], "2026-12-28");
    let unplanned = alex.month("2026-12-27").await["unplanned"].clone();
    let days: Vec<_> = unplanned
        .as_array()
        .unwrap()
        .iter()
        .map(|tx| tx["booked_on"].as_str().unwrap())
        .collect();
    assert_eq!(
        days,
        [
            "2026-12-20",
            "2026-12-20",
            "2026-12-20",
            "2026-12-20",
            "2026-12-26"
        ]
    );
}

/// The payment of a card kept by hand may only be seen leaving checking: a rule
/// says where it went, and it pays the statement.
#[sqlx::test(migrations = "../../migrations")]
async fn a_payment_seen_only_where_it_left_pays_the_card(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let main = alex.checking().await;
    let gold = alex.gold(Some(&main)).await;
    alex.write(&gold, "2026-11-20", -30_000, "Shoes", Value::Null)
        .await;
    alex.write(&main, "2026-12-08", -30_000, "PAG CARTAO GOLD", Value::Null)
        .await;
    let rule = json!({ "account_id": main, "counterparty_iban": null,
                       "description": "PAG CARTAO", "to_account_id": gold });
    alex.add("/api/rules", rule).await;

    let path = format!("/api/cards/{gold}?today=2026-12-18&statement=2026-11-01");
    let shown = alex.get(&path).await["shown"].clone();
    assert_eq!(shown["statement"]["status"], "paid");
    assert_eq!(names(&shown["payments"]), ["PAG CARTAO GOLD"]);
    assert_eq!(shown["payments"][0]["amount_minor"], 30_000);
    assert_eq!(alex.account(&gold).await["balance_minor"], 0);
    let month = alex.month("2026-12-18").await;
    assert_eq!(month["cascade"]["unplanned_minor"], 0);
    assert_eq!(month["cascade"]["saving_minor"], 0);
}
