//! Card purchases in instalments and the payment of a statement (spec 07),
//! against Postgres (see `db.rs` for `DATABASE_URL`). The rules are tested in
//! `rahvo-domain`; here, what is stored, what the month and the statements make
//! of it, and that no one sees another user's.

mod common;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use chrono::{Datelike, Days, Months, NaiveDate, Utc};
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

    async fn does(&self, method: Method, path: &str, body: Option<Value>) -> Value {
        let (status, answer) = self.send(method, path, body).await;
        assert!(status.is_success(), "{path}: {status} {answer}");
        answer
    }

    async fn get(&self, path: &str) -> Value {
        self.does(Method::GET, path, None).await
    }

    async fn post(&self, path: &str, body: Value) -> Value {
        self.does(Method::POST, path, Some(body)).await
    }

    async fn add(&self, path: &str, body: Value) -> String {
        self.post(path, body).await["id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn refused(&self, method: Method, path: &str, body: Value, code: &str) {
        let (status, answer) = self.send(method, path, Some(body)).await;
        assert!(status.is_client_error(), "{path}: {status} {answer}");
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

    async fn write(&self, account: &str, on: &str, amount: i64, what: &str) -> String {
        self.add("/api/transactions", written(account, on, amount, what))
            .await
    }

    async fn month(&self, today: &str) -> Value {
        self.get(&format!("/api/month?today={today}")).await["month"].clone()
    }

    async fn statement(&self, card: &str, today: &str, month: &str) -> Value {
        let path = format!("/api/cards/{card}?today={today}&statement={month}");
        self.get(&path).await["shown"].clone()
    }

    async fn questions(&self) -> Vec<Value> {
        self.get("/api/review").await.as_array().unwrap().clone()
    }

    async fn answer(&self, answer: Value) -> Value {
        self.post("/api/review/answers", answer).await
    }
}

fn written(account: &str, on: &str, amount: i64, what: &str) -> Value {
    json!({ "account_id": account, "booked_on": on, "amount_minor": amount, "description": what,
            "counterparty_name": null, "plan_item_id": null, "flow": null })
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

fn server(pool: PgPool) -> Router {
    let state = AppState::new(pool);
    state.setup.set("K7QM-4TPA");
    app(state)
}

fn six(purchase: &str) -> Value {
    json!({ "transaction_id": purchase, "count": 6, "first_statement": null,
            "total_minor": null })
}

const SPLIT: &str = "/api/instalments?today=2026-12-18";

#[sqlx::test(migrations = "../../migrations")]
async fn a_split_purchase_is_billed_and_counted_one_instalment_at_a_time(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let gold = alex.gold(None).await;
    let laptop = alex.write(&gold, "2026-10-02", -60_000, "Laptop").await;
    alex.write(&gold, "2026-12-03", -5_000, "Dinner").await;
    let whole = alex.statement(&gold, "2026-12-18", "2026-10-01").await;
    assert_eq!(whole["statement"]["total_minor"], 60_000);

    // What it would do, without doing it.
    let tried = alex
        .post("/api/instalments/preview?today=2026-12-18", six(&laptop))
        .await;
    assert_eq!(tried["total_minor"], 60_000);
    assert_eq!(tried["instalments"].as_array().unwrap().len(), 6);
    assert_eq!(
        tried["first_statements"],
        json!([
            { "month": "2026-10-01", "closes_on": "2026-10-27" },
            { "month": "2026-11-01", "closes_on": "2026-11-27" },
            { "month": "2026-12-01", "closes_on": "2026-12-27" },
        ])
    );
    let change = json!({ "change": "split_purchase", "split": six(&laptop) });
    let months = alex
        .post("/api/month/preview?today=2026-12-18", change)
        .await;
    let fixed = |side: &str| months[side]["month"]["cascade"]["fixed_minor"].clone();
    assert_eq!((fixed("before"), fixed("after")), (json!(0), json!(10_000)));
    assert_eq!(
        alex.get(SPLIT).await["plans"],
        json!([]),
        "nothing was saved"
    );

    let plan = alex.post(SPLIT, six(&laptop)).await;
    assert_eq!(plan["name"], "Laptop");
    assert_eq!(plan["bought_on"], "2026-10-02");
    assert_eq!(plan["purchase_minor"], 60_000);
    let states: Vec<&str> = plan["instalments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["state"].as_str().unwrap())
        .collect();
    assert_eq!(
        states,
        ["billed", "billed", "open", "to_come", "to_come", "to_come"]
    );

    // Each statement asks for its instalment, never for the whole.
    let october = alex.statement(&gold, "2026-12-18", "2026-10-01").await;
    assert_eq!(october["statement"]["total_minor"], 10_000);
    assert_eq!(october["statement"]["purchases"], 0);
    let december = alex.statement(&gold, "2026-12-18", "2026-12-01").await;
    // October's and November's were not paid here.
    assert_eq!(december["statement"]["carried_minor"], 20_000);
    assert_eq!(december["statement"]["total_minor"], 35_000);
    assert_eq!(december["statement"]["instalments"], 1);
    assert_eq!(december["statement"]["instalments_minor"], 10_000);
    let line = &december["lines"][0];
    assert_eq!(line["id"], json!(laptop), "it says where it came from");
    assert_eq!(line["name"], "Laptop");
    assert_eq!(line["on"], "2026-12-27");
    assert_eq!(
        line["instalment"],
        json!({ "plan_id": plan["id"], "number": 3, "count": 6 })
    );
    assert_eq!(december["lines"][1]["instalment"], Value::Null);

    // The month has it on the Fixed line before the statement closes.
    let month = alex.month("2026-12-18").await;
    assert_eq!(month["cascade"]["fixed_minor"], 10_000);
    assert_eq!(month["cascade"]["instalments_minor"], 10_000);
    assert_eq!(month["cascade"]["unplanned_minor"], 5_000);
    let one = &month["instalments"][0];
    assert_eq!(one["transaction_id"], json!(laptop));
    assert_eq!(
        (&one["number"], &one["on"]),
        (&json!(3), &json!("2026-12-27"))
    );
    assert_eq!(one["month"], "2026-12-01");
    assert_eq!(one["states"].as_array().unwrap().len(), 6);
    assert_eq!(
        month["committed_next"],
        json!({ "count": 1, "amount_minor": 10_000 })
    );
    // October, where it was bought, has only its instalment.
    let past = alex
        .get("/api/month?today=2026-12-18&period=2026-10-15")
        .await["month"]
        .clone();
    assert_eq!(past["cascade"]["fixed_minor"], 10_000);
    assert_eq!(past["cascade"]["unplanned_minor"], 0);
    assert_eq!(past["committed_next"], Value::Null);

    // Where the money went says the same.
    let path = "/api/analytics/spending?today=2026-12-18&from=2026-10-15";
    let spending = alex.get(path).await["spending"].clone();
    assert_eq!(spending["spent_minor"], 10_000);
    let shown = &spending["categories"][0]["transactions"][0];
    assert_eq!(shown["id"], json!(laptop));
    assert_eq!(shown["instalment"]["number"], 1);

    // What is owed on the card is still the whole.
    let accounts = alex.get("/api/accounts").await;
    assert_eq!(accounts[0]["balance_minor"], -65_000);

    let id = plan["id"].as_str().unwrap();
    alex.does(Method::DELETE, &format!("/api/instalments/{id}"), None)
        .await;
    let again = alex.statement(&gold, "2026-12-18", "2026-10-01").await;
    assert_eq!(again["statement"]["total_minor"], 60_000);
    assert_eq!(
        alex.month("2026-12-18").await["instalments"],
        json!([]),
        "back in October, in full"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_plan_ends_on_the_statement_that_bills_the_rest(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let gold = alex.gold(None).await;
    let laptop = alex.write(&gold, "2026-10-02", -60_000, "Laptop").await;
    let plan = alex.post(SPLIT, six(&laptop)).await;
    let end = format!("/api/instalments/{}/end", plan["id"].as_str().unwrap());
    let put = format!("{end}?today=2026-12-18");
    for month in ["2026-09-01", "2027-04-01"] {
        let body = json!({ "month": month, "why": "paid_off" });
        alex.refused(Method::PUT, &put, body, "end_statement_invalid")
            .await;
    }
    let body = json!({ "month": "2026-12-01", "why": "paid_off" });
    let change = json!({ "change": "end_instalments", "id": plan["id"], "end": body });
    let tried = alex
        .post("/api/month/preview?today=2026-12-18", change)
        .await;
    assert_eq!(
        tried["after"]["month"]["cascade"]["instalments_minor"],
        40_000
    );
    alex.does(Method::PUT, &put, Some(body.clone())).await;
    let december = alex.statement(&gold, "2026-12-18", "2026-12-01").await;
    assert_eq!(december["statement"]["instalments_minor"], 40_000);
    let month = alex.month("2026-12-18").await;
    assert_eq!(month["cascade"]["fixed_minor"], 40_000);
    assert_eq!(month["committed_next"], Value::Null);
    let plans = alex.get(SPLIT).await["plans"].clone();
    assert_eq!(plans[0]["ended"], body);

    alex.does(Method::DELETE, &end, None).await;
    let month = alex.month("2026-12-18").await;
    assert_eq!(month["cascade"]["fixed_minor"], 10_000);
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_a_card_purchase_is_split_and_only_by_its_owner(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let main = alex.checking().await;
    let gold = alex.gold(None).await;
    let laptop = alex.write(&gold, "2026-10-02", -60_000, "Laptop").await;
    let refund = alex.write(&gold, "2026-10-03", 1_000, "Refund").await;
    let rent = alex.write(&main, "2026-10-03", -50_000, "Rent").await;
    let post = Method::POST;
    let with = |field: &str, value: Value| {
        let mut body = six(&laptop);
        body[field] = value;
        body
    };
    for (body, code) in [
        (six(&refund), "not_a_card_purchase"),
        (six(&rent), "not_a_card_purchase"),
        (six(&Uuid::nil().to_string()), "not_a_card_purchase"),
        (with("count", json!(1)), "instalment_count_invalid"),
        (with("count", json!(100)), "instalment_count_invalid"),
        (
            with("first_statement", json!("2027-01-01")),
            "first_statement_invalid",
        ),
        (
            with("total_minor", json!(59_999)),
            "instalments_total_invalid",
        ),
    ] {
        alex.refused(post.clone(), SPLIT, body, code).await;
    }
    rui.refused(post.clone(), SPLIT, six(&laptop), "not_a_card_purchase")
        .await;

    let mut body = with("first_statement", json!("2026-11-01"));
    body["total_minor"] = json!(62_000);
    let plan = alex.post(SPLIT, body).await;
    assert_eq!(plan["total_minor"], 62_000);
    assert_eq!(plan["instalments"][0]["month"], "2026-11-01");
    assert_eq!(plan["instalments"][0]["amount_minor"], 10_335);
    alex.refused(post.clone(), SPLIT, six(&laptop), "already_in_instalments")
        .await;

    // To anyone else there is no such plan.
    let path = format!("/api/instalments/{}", plan["id"].as_str().unwrap());
    let end = json!({ "month": "2026-12-01", "why": "refunded" });
    let ended = format!("{path}/end");
    rui.refused(Method::PUT, &ended, end, "not_found").await;
    for path in [&ended, &path] {
        rui.refused(Method::DELETE, path, Value::Null, "not_found")
            .await;
    }
    assert_eq!(rui.get(SPLIT).await["plans"], json!([]));
    assert_eq!(alex.get(SPLIT).await["plans"].as_array().unwrap().len(), 1);

    // A card without its days has no statements to bill it.
    let bare = alex
        .add(
            "/api/accounts?today=2026-10-01",
            json!({ "name": "Bare", "kind": "credit_card", "currency": "EUR",
                    "balance_minor": 0 }),
        )
        .await;
    let chair = alex.write(&bare, "2026-10-02", -9_000, "Chair").await;
    alex.refused(post, SPLIT, six(&chair), "card_days_missing")
        .await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_purchase_written_again_keeps_its_instalments(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let main = alex.checking().await;
    let gold = alex.gold(None).await;
    let laptop = alex.write(&gold, "2026-10-02", -60_000, "Laptop").await;
    alex.post(SPLIT, six(&laptop)).await;
    let edit = async |id: &str, body: Value| {
        let path = format!("/api/transactions/{id}");
        let answer = alex.does(Method::PUT, &path, Some(body)).await;
        answer["id"].as_str().unwrap().to_owned()
    };
    // Another amount, and on November's statement.
    let laptop = edit(&laptop, written(&gold, "2026-10-28", -66_000, "Laptop")).await;
    let plan = alex.get(SPLIT).await["plans"][0].clone();
    assert_eq!(plan["transaction_id"], json!(laptop));
    assert_eq!(plan["total_minor"], 66_000);
    assert_eq!(plan["instalments"][0]["month"], "2026-11-01");

    let path = format!("/api/transactions/{laptop}");
    alex.does(Method::DELETE, &path, None).await;
    assert_eq!(alex.get(SPLIT).await["plans"], json!([]));
    let back = alex.post(&format!("{path}/restore"), Value::Null).await;
    let back = back["id"].as_str().unwrap();
    assert_eq!(alex.get(SPLIT).await["plans"][0]["transaction_id"], back);

    // Paid from an account, it is no card purchase anymore.
    edit(back, written(&main, "2026-10-28", -66_000, "Laptop")).await;
    assert_eq!(alex.get(SPLIT).await["plans"], json!([]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn lines_that_read_like_instalments_are_asked_about(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let today = Utc::now().date_naive();
    let gold = alex.gold(None).await;
    let on = |back: u32| (today - Days::new(2) - Months::new(back)).to_string();
    let first = alex
        .write(&gold, &on(1), -4_000, "CURSO ONLINE 01/04")
        .await;
    let second = alex
        .write(&gold, &on(0), -4_000, "CURSO ONLINE 02/04")
        .await;

    let asked = alex.questions().await;
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0]["question"], "instalments");
    assert_eq!(asked[0]["transaction"]["id"], json!(second));
    assert_eq!(asked[0]["name"], "CURSO ONLINE");
    assert_eq!(
        (&asked[0]["number"], &asked[0]["total_minor"]),
        (&json!(2), &json!(16_000))
    );
    assert_eq!(asked[0]["instalments"][0]["transaction_id"], json!(first));
    assert_eq!(rui.questions().await, Vec::<Value>::new());

    let no = json!({ "answer": "not_instalments", "transaction_id": second });
    rui.refused(
        Method::POST,
        "/api/review/answers",
        no.clone(),
        "question_gone",
    )
    .await;
    let answered = alex.answer(no.clone()).await;
    assert!(alex.questions().await.is_empty());
    let declined = alex.get("/api/instalments").await["declined"].clone();
    assert_eq!(declined.as_array().unwrap().len(), 2);
    assert_eq!(declined[0]["count"], 4);
    alex.post("/api/review/undo", answered).await;
    assert_eq!(alex.questions().await.len(), 1);

    // A no can become a yes, from the transaction.
    alex.answer(no).await;
    let yes = json!({ "answer": "instalments", "transaction_id": first });
    let answered = alex.answer(yes).await;
    assert!(alex.questions().await.is_empty());
    let all = alex.get("/api/instalments").await;
    assert_eq!(all["declined"], json!([]));
    let plan = &all["plans"][0];
    assert_eq!(plan["id"], answered["instalment_plan_id"]);
    assert_eq!(plan["purchase_minor"], Value::Null);
    let states = |plan: &Value| -> Vec<String> {
        let all = plan["instalments"].as_array().unwrap();
        all.iter()
            .map(|one| one["state"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(states(plan), ["billed", "billed", "to_come", "to_come"]);

    // They count as Fixed, and the next month has one committed.
    let month = alex.get("/api/month").await["month"].clone();
    assert_eq!(month["cascade"]["unplanned_minor"], 0, "{month}");
    assert_eq!(
        month["cascade"]["fixed_minor"],
        month["cascade"]["instalments_minor"]
    );
    assert_ne!(month["instalments"], json!([]));

    alex.post("/api/review/undo", answered).await;
    assert_eq!(alex.questions().await.len(), 1);

    // Undone from the plan, it is not asked about again.
    let yes = json!({ "answer": "instalments", "transaction_id": second });
    let answered = alex.answer(yes).await;
    let id = answered["instalment_plan_id"].as_str().unwrap();
    alex.does(Method::DELETE, &format!("/api/instalments/{id}"), None)
        .await;
    assert!(alex.questions().await.is_empty());
}

/// The payment of a statement that closed some days ago: what was bought, the day
/// it closed on, and the card's settings.
fn closed_lately(today: NaiveDate, pays_from: Option<&str>) -> (NaiveDate, NaiveDate, Value) {
    let closed = today - Days::new(5);
    let settings = json!({ "credit_limit_minor": null, "closing_day": closed.day(),
                           "due_day": (today + Days::new(10)).day(), "pays_from": pays_from,
                           "entry": "purchases" });
    (closed - Days::new(3), closed, settings)
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_payment_of_a_statement_is_recognised(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let today = Utc::now().date_naive();
    let main = alex.checking().await;
    let gold = alex.gold(None).await;
    let (bought, _, settings) = closed_lately(today, Some(&main));
    let path = format!("/api/cards/{gold}");
    alex.write(&gold, &bought.to_string(), -41_000, "Sofa")
        .await;
    let paid_on = (today - Days::new(2)).to_string();
    let came_on = (today - Days::new(1)).to_string();
    let debit = alex.write(&main, &paid_on, -41_000, "PAG CARTAO").await;
    let credit = alex.write(&gold, &came_on, 41_000, "Thank you").await;

    // The amount and the days alone are no proof.
    let days_only = json!({ "credit_limit_minor": null, "closing_day": null, "due_day": null,
                            "pays_from": null, "entry": "purchases" });
    alex.does(Method::PUT, &path, Some(days_only)).await;
    let asked = alex.questions().await;
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0]["question"], "pair");
    assert_eq!(asked[0]["choices"][0]["signals"], json!([]));

    // What the user says of the card is worth asking no more.
    alex.does(Method::PUT, &path, Some(settings.clone())).await;
    assert!(alex.questions().await.is_empty());
    let why_path = format!("/api/transactions/{debit}/transfer");
    let why = alex.get(&why_path).await;
    assert_eq!(why["confidence_pct"], 95);
    assert_eq!(
        why["reasons"],
        json!([
            { "why": "same_amount", "pct": 40 },
            { "why": "days_apart", "pct": 15 },
            { "why": "pays_card", "pct": 20 },
            { "why": "statement_total", "pct": 20 },
        ])
    );
    assert_eq!(why["statement"]["account_id"], json!(gold));
    assert_eq!(why["statement"]["total_minor"], 41_000);
    assert_eq!(
        alex.get(&format!("/api/transactions/{credit}/transfer"))
            .await,
        why
    );
    rui.refused(Method::GET, &why_path, Value::Null, "not_found")
        .await;
    let accounts = alex.get("/api/accounts").await;
    let card = accounts
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == json!(gold));
    assert_eq!(card.unwrap()["card"]["settings"]["payer_signal_pct"], 20);

    // Each user may make them worth less.
    let mut less = settings;
    less["payer_signal_pct"] = json!(0);
    less["total_signal_pct"] = json!(5);
    alex.does(Method::PUT, &path, Some(less.clone())).await;
    let asked = alex.questions().await;
    assert_eq!(asked[0]["choices"][0]["confidence_pct"], 60);
    assert_eq!(
        asked[0]["choices"][0]["signals"],
        json!(["pays_card", "statement_total"])
    );
    less["total_signal_pct"] = json!(101);
    alex.refused(Method::PUT, &path, less, "signal_invalid")
        .await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_split_purchase_leaves_the_statement_equal_to_its_payment(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let today = Utc::now().date_naive();
    let main = alex.checking().await;
    let gold = alex.gold(None).await;
    let (bought, _, settings) = closed_lately(today, Some(&main));
    let path = format!("/api/cards/{gold}");
    alex.does(Method::PUT, &path, Some(settings)).await;
    let sofa = alex
        .write(&gold, &bought.to_string(), -60_000, "Sofa")
        .await;
    // The bank asks for the first of six.
    let on = (today - Days::new(2)).to_string();
    alex.write(&main, &on, -10_000, "PAG CARTAO").await;
    alex.write(&gold, &on, 10_000, "Thank you").await;
    assert_eq!(alex.questions().await.len(), 1);
    let why = async || {
        let all = alex.get("/api/transactions").await;
        let all = all["transactions"]
            .as_array()
            .or(all.as_array())
            .unwrap()
            .clone();
        let paid = all.iter().find(|tx| tx["amount_minor"] == -10_000).unwrap();
        let id = paid["id"].as_str().unwrap().to_owned();
        alex.get(&format!("/api/transactions/{id}/transfer")).await["confidence_pct"].clone()
    };
    assert_eq!(why().await, 80);
    alex.post("/api/instalments", six(&sofa)).await;
    assert_eq!(why().await, 100, "it equals the statement now");
    assert!(alex.questions().await.is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_payment_of_a_card_kept_by_hand_is_asked_once(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let today = Utc::now().date_naive();
    let main = alex.checking().await;
    let ago = |days: u64| (today - Days::new(days)).to_string();
    let paid = alex.write(&main, &ago(3), -41_000, "PAG CARTAO GOLD").await;
    // Without a card there is nothing to ask: it is an expense.
    assert!(alex.questions().await.is_empty());
    let unplanned = async || {
        let month = alex.get(&format!("/api/month?period={}", ago(3))).await;
        month["month"]["cascade"]["unplanned_minor"].clone()
    };
    assert_eq!(unplanned().await, 41_000);

    let gold = alex.gold(Some(&main)).await;
    let asked = alex.questions().await;
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0]["question"], "card_payment");
    assert_eq!(asked[0]["account_ids"], json!([gold]));
    assert_eq!(asked[0]["debits"][0]["id"], json!(paid));
    let rule = asked[0]["rule"].clone();
    assert_eq!(rule["description"], "PAG CARTAO GOLD");
    assert_eq!(rule["to_account_id"], json!(gold));

    let yes = json!({ "answer": "card_payment", "transaction_ids": [paid], "account_id": gold,
                      "rule": rule });
    let path = "/api/review/answers";
    rui.refused(Method::POST, path, yes.clone(), "question_gone")
        .await;
    let mut wrong = yes.clone();
    wrong["account_id"] = json!(main);
    alex.refused(Method::POST, path, wrong, "question_gone")
        .await;
    let answered = alex.answer(yes).await;
    assert!(alex.questions().await.is_empty());
    assert_eq!(unplanned().await, 0);
    // The rule answers for the next one.
    let next = alex.write(&main, &ago(1), -5_000, "PAG CARTAO GOLD").await;
    assert!(alex.questions().await.is_empty());
    assert_eq!(unplanned().await, 0);
    alex.does(Method::DELETE, &format!("/api/transactions/{next}"), None)
        .await;

    alex.post("/api/review/undo", answered).await;
    let no = json!({ "answer": "not_card_payment", "transaction_ids": [paid], "rule": null });
    let answered = alex.answer(no).await;
    assert!(alex.questions().await.is_empty());
    assert_eq!(unplanned().await, 41_000);
    alex.post("/api/review/undo", answered).await;
    assert_eq!(alex.questions().await.len(), 1);
}

/// In 3, at 9.9% a year and 4% of tax on the interest.
fn fixed(purchase: &str) -> Value {
    json!({ "transaction_id": purchase, "count": 3, "first_statement": null,
            "total_minor": null,
            "interest": { "rate_millipct": 9_900, "tax_millipct": 4_000 } })
}

const NOVEMBER: &str = "/api/instalments?today=2026-11-20";

/// The plan of a purchase, as of 20 November.
async fn plan_of(user: &User<'_>, name: &str) -> Value {
    let plans = user.get(NOVEMBER).await["plans"].clone();
    let mut plans = plans.as_array().unwrap().iter();
    plans.find(|plan| plan["name"] == name).unwrap().clone()
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_statement_of_fixed_payments_is_paid_by_what_the_bank_asked_for(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let gold = alex.gold(None).await;
    for (on, amount, what) in [
        ("2026-10-02", -73_000, "Sofa"),
        ("2026-10-03", -30_000, "Lamp"),
        ("2026-10-04", -45_000, "Desk"),
    ] {
        let id = alex.write(&gold, on, amount, what).await;
        alex.post(NOVEMBER, fixed(&id)).await;
    }
    let sofa = plan_of(&alex, "Sofa").await;
    assert_eq!(
        sofa["interest"],
        json!({ "rate_millipct": 9_900, "tax_millipct": 4_000 })
    );
    assert_eq!(sofa["total_minor"], 74_255);
    let parts = |plan: &Value| -> Vec<(i64, i64)> {
        let all = plan["instalments"].as_array().unwrap().iter();
        all.map(|one| {
            let minor = |field: &str| one[field].as_i64().unwrap();
            (minor("amount_minor"), minor("capital_minor"))
        })
        .collect()
    };
    assert_eq!(
        parts(&sofa),
        [(24_752, 24_126), (24_752, 24_333), (24_751, 24_541)]
    );

    // What the bank writes of the first month, a cent more for the desk.
    let mut lines = Vec::new();
    for (on, amount, what) in [
        ("2026-10-05", -103, "IMP DO SELO S/PAG FRAC"),
        ("2026-10-05", -42, "IMP DO SELO S/PAG FRAC"),
        ("2026-10-05", -63, "IMP DO SELO S/PAG FRAC"),
        ("2026-10-20", -2_000, "Bakery"),
        ("2026-10-27", -602, "JUROS PAG FRAC"),
        ("2026-10-27", -248, "JUROS PAG FRAC"),
        ("2026-10-27", -372, "JUROS PAG FRAC"),
        ("2026-10-27", -24, "IMP DO SELO S/JUROS"),
        ("2026-10-27", -10, "IMP DO SELO S/JUROS"),
        ("2026-10-27", -15, "IMP DO SELO S/JUROS"),
    ] {
        lines.push(alex.write(&gold, on, amount, what).await);
    }
    let desk = plan_of(&alex, "Desk").await;
    let first = &desk["instalments"][0];
    assert_eq!(first["amount_minor"], 15_258, "the payment is the same");
    assert_eq!(first["capital_minor"], 15_258 - 372 - 15);
    assert_eq!(
        first["charges"],
        json!({
            "interest": { "amount_minor": 372, "transaction_id": lines[6], "by_hand": false },
            "tax": { "amount_minor": 15, "transaction_id": lines[9], "by_hand": false },
        })
    );
    let payments = 24_752 + 10_172 + 15_258;
    let asked = payments + 103 + 42 + 63 + 2_000;
    let mut paid = written(&gold, "2026-11-08", asked, "Payment received");
    paid["flow"] = json!("transfer");
    alex.add("/api/transactions", paid).await;

    let october = alex.statement(&gold, "2026-11-20", "2026-10-01").await["statement"].clone();
    assert_eq!(october["total_minor"], asked);
    assert_eq!(october["instalments_minor"], payments);
    assert_eq!(october["purchases"], 4, "the taxes charged once stay lines");
    assert_eq!(october["status"], "paid");
    assert_eq!(october["left_minor"], 0);
    let november = alex.statement(&gold, "2026-11-20", "2026-11-01").await["statement"].clone();
    assert_eq!(november["carried_minor"], 0);
    assert_eq!(november["total_minor"], payments);

    // The interest is inside the instalments of the month, and counts once.
    let month = alex
        .get("/api/month?today=2026-11-20&period=2026-10-15")
        .await["month"]
        .clone();
    assert_eq!(month["cascade"]["fixed_minor"], payments);
    assert_eq!(month["cascade"]["unplanned_minor"], 2_208);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_instalment_is_corrected_by_its_owner(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let gold = alex.gold(None).await;
    let sofa = alex.write(&gold, "2026-10-02", -73_000, "Sofa").await;
    let lamp = alex.write(&gold, "2026-10-03", -30_000, "Lamp").await;
    let fee = alex.write(&gold, "2026-10-27", -650, "Encargos").await;
    let mut wrong = fixed(&sofa);
    wrong["interest"]["rate_millipct"] = json!(0);
    alex.refused(Method::POST, NOVEMBER, wrong, "instalment_interest_invalid")
        .await;
    let mut wrong = fixed(&sofa);
    wrong["total_minor"] = json!(75_000);
    alex.refused(Method::POST, NOVEMBER, wrong, "instalments_total_invalid")
        .await;
    let one = alex.post(NOVEMBER, fixed(&sofa)).await;
    let other = alex.post(NOVEMBER, fixed(&lamp)).await;

    let path = |plan: &Value, number: u32| {
        let id = plan["id"].as_str().unwrap();
        format!("/api/instalments/{id}/{number}?today=2026-11-20")
    };
    let said = |capital: Option<i64>, interest: Option<&str>, tax: Option<&str>| {
        json!({ "capital_minor": capital, "interest_transaction_id": interest,
                "tax_transaction_id": tax })
    };
    let put = Method::PUT;
    let first = path(&one, 1);
    for (path, body, code) in [
        (
            &first,
            said(Some(73_001), None, None),
            "instalment_capital_invalid",
        ),
        (
            &first,
            said(None, Some(&lamp), None),
            "not_an_instalment_charge",
        ),
        (
            &first,
            said(None, Some(&fee), Some(&fee)),
            "not_an_instalment_charge",
        ),
        (&path(&one, 4), said(Some(100), None, None), "not_found"),
    ] {
        alex.refused(put.clone(), path, body, code).await;
    }
    rui.refused(
        put.clone(),
        &first,
        said(Some(100), None, None),
        "not_found",
    )
    .await;

    alex.does(
        put.clone(),
        &first,
        Some(said(Some(24_000), Some(&fee), None)),
    )
    .await;
    alex.refused(
        put.clone(),
        &path(&other, 1),
        said(None, Some(&fee), None),
        "not_an_instalment_charge",
    )
    .await;
    let plan = plan_of(&alex, "Sofa").await;
    let corrected = &plan["instalments"][0];
    assert_eq!(corrected["capital_minor"], 24_000);
    assert_eq!(corrected["by_hand"], true);
    assert_eq!(corrected["amount_minor"], 24_000 + 650 + 26);
    assert_eq!(corrected["charges"]["interest"]["by_hand"], true);
    let capital: i64 = plan["instalments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["capital_minor"].as_i64().unwrap())
        .sum();
    assert_eq!(capital, 73_000);
    let statement = alex.statement(&gold, "2026-11-20", "2026-10-01").await["statement"].clone();
    assert_eq!(
        statement["purchases"], 0,
        "the fee is inside the instalment"
    );

    // The line written again is still its interest.
    let body = written(&gold, "2026-10-27", -660, "Encargos");
    alex.does(put.clone(), &format!("/api/transactions/{fee}"), Some(body))
        .await;
    let interest = plan_of(&alex, "Sofa").await["instalments"][0]["charges"]["interest"].clone();
    assert_eq!(interest["amount_minor"], 660);
    assert_eq!(interest["by_hand"], true);

    // The purchase cost something else: what each one pays is worked out again.
    let body = written(&gold, "2026-10-02", -72_000, "Sofa");
    alex.does(
        put.clone(),
        &format!("/api/transactions/{sofa}"),
        Some(body),
    )
    .await;
    let plan = plan_of(&alex, "Sofa").await;
    assert_eq!(plan["instalments"][0]["by_hand"], false);

    // Nothing said is as it was worked out.
    alex.does(put, &first, Some(said(None, None, None))).await;
    let interest = plan_of(&alex, "Sofa").await["instalments"][0]["charges"]["interest"].clone();
    assert_eq!(
        interest,
        json!({ "amount_minor": 594, "transaction_id": null, "by_hand": false })
    );
}
