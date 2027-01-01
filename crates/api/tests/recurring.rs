//! Plan items suggested in Review from payments that repeat (spec 01), against
//! Postgres (see `db.rs` for `DATABASE_URL`). What repeats is tested in
//! `rahvo-domain`; here, what Review asks, what an answer writes, and that no one
//! sees another user's.

mod common;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use chrono::{Days, NaiveDate, Utc};
use common::{assert_error, call};
use rahvo_api::{AppState, app};
use serde_json::{Value, json};
use sqlx::PgPool;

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

    async fn add(&self, path: &str, body: Value) -> String {
        let made = self.does(Method::POST, path, Some(body)).await;
        made["id"].as_str().unwrap().to_owned()
    }

    async fn questions(&self) -> Vec<Value> {
        self.get("/api/review").await.as_array().unwrap().clone()
    }

    async fn answer(&self, answer: &Value) -> Value {
        self.does(Method::POST, "/api/review/answers", Some(answer.clone()))
            .await
    }

    async fn refused(&self, answer: &Value, code: &str) {
        let (status, body) = self
            .send(Method::POST, "/api/review/answers", Some(answer.clone()))
            .await;
        assert!(status.is_client_error(), "{status} {body}");
        assert_error(&body, code);
    }

    async fn undo(&self, answered: Value) {
        self.does(Method::POST, "/api/review/undo", Some(answered))
            .await;
    }

    async fn account(&self) -> String {
        let account = json!({ "name": "Main", "kind": "checking", "currency": "EUR" });
        self.add("/api/accounts", account).await
    }

    /// The ids of these payments, in the order they are given.
    async fn pays(&self, account: &str, to: &str, payments: &[(u64, i64)]) -> Vec<String> {
        let mut ids = Vec::new();
        for (ago, minor) in payments {
            let paid = json!({
                "account_id": account, "booked_on": day(*ago), "amount_minor": -minor,
                "description": to, "counterparty_name": to, "plan_item_id": null,
            });
            ids.push(self.add("/api/transactions", paid).await);
        }
        ids
    }

    async fn plan(&self) -> Value {
        self.get("/api/plan-items").await
    }
}

fn day(ago: u64) -> NaiveDate {
    Utc::now().date_naive() - Days::new(ago)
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
    let cookie = answer.session_cookie();
    let alex = User { app, cookie };
    let rui = json!({ "name": "Rui", "email": "rui@example.com",
                      "password": "another long passphrase" });
    alex.add("/api/users", rui.clone()).await;
    let answer = call(app, Method::POST, "/api/session", None, Some(rui)).await;
    let cookie = answer.session_cookie();
    (alex, User { app, cookie })
}

/// Newest first, as Review shows them.
const BARBER: [(u64, i64); 4] = [(2, 2_200), (49, 2_200), (105, 2_000), (154, 2_000)];

fn barber(name: &str) -> Value {
    json!({
        "type": "fixed", "name": name, "amount_minor": 2_200, "due_day": null,
        "applies_from": day(2),
        "repeat": { "kind": "about_weeks", "every": 6, "to": 8, "on": day(2) },
    })
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_repeats_is_suggested_and_added_to_the_plan(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let account = alex.account().await;
    let paid = alex.pays(&account, "Barber", &BARBER).await;
    alex.pays(&account, "Bookshop", &[(3, 900), (30, 1_900), (60, 3_100)])
        .await;
    alex.pays(&account, "Registry", &[(260, 1_500), (638, 1_400)])
        .await;

    let asked = alex.questions().await;
    assert_eq!(asked.len(), 2, "{asked:?}");
    let question = &asked[0];
    assert_eq!(question["question"], "plan_item");
    assert_eq!(question["name"], "Barber");
    assert_eq!(question["amount_minor"], 2_200);
    assert_eq!(question["due_day"], Value::Null);
    assert_eq!(question["repeat"], barber("Barber")["repeat"]);
    let next = json!({ "on": day(2) + Days::new(42), "until": day(2) + Days::new(56) });
    assert_eq!(question["next"], next);
    let ids: Vec<&Value> = question["payments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["id"])
        .collect();
    assert_eq!(json!(ids), json!(paid));
    assert_eq!(asked[1]["name"], "Registry");
    assert_eq!(asked[1]["repeat"]["kind"], "every_months");
    assert_eq!(asked[1]["repeat"]["every"], 12);
    assert!(rui.questions().await.is_empty());

    let yes =
        json!({ "answer": "plan_item", "transaction_id": paid[0], "item": barber("Haircut") });
    rui.refused(&yes, "question_gone").await;
    let mut saving = yes.clone();
    saving["item"]["type"] = json!("saving");
    alex.refused(&saving, "not_an_expense_item").await;
    let mut nameless = yes.clone();
    nameless["item"]["name"] = json!(" ");
    let (status, _) = alex
        .send(Method::POST, "/api/review/answers", Some(nameless))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(alex.plan().await, json!([]));

    // The preview of the form tries the same, and saves nothing.
    let today = day(0);
    let change = json!({ "change": "answer_review", "answer": yes });
    let path = format!("/api/month/preview?today={today}");
    let tried = alex.does(Method::POST, &path, Some(change)).await;
    assert!(tried["after"]["month"].is_object(), "{tried}");
    assert_eq!(alex.plan().await, json!([]));

    // Added as the form was left, with its payments.
    let answered = alex.answer(&yes).await;
    let plan = alex.plan().await;
    assert_eq!(plan[0]["id"], answered["plan_item_id"]);
    assert_eq!(plan[0]["versions"][0]["name"], "Haircut");
    assert_eq!(plan[0]["versions"][0]["repeat"], yes["item"]["repeat"]);
    let ahead = alex
        .get(&format!("/api/plan-items/outlook?today={today}"))
        .await;
    assert_eq!(ahead["items"][0]["next"]["due"], next);
    assert_eq!(alex.questions().await.len(), 1);
    alex.refused(&yes, "question_gone").await;

    // Undone, it is asked again, and the item is gone.
    alex.undo(answered).await;
    assert_eq!(alex.plan().await, json!([]));
    assert_eq!(alex.questions().await.len(), 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_is_no_plan_item_is_not_suggested_again(pool: PgPool) {
    let app = server(pool);
    let (alex, rui) = two_users(&app).await;
    let account = alex.account().await;
    let paid = alex.pays(&account, "Barber", &BARBER).await;
    let theirs = rui.account().await;
    rui.pays(&theirs, "Barber", &BARBER).await;

    let no = json!({ "answer": "not_plan_item", "transaction_id": paid[0] });
    rui.refused(&no, "question_gone").await;
    let answered = alex.answer(&no).await;
    assert!(alex.questions().await.is_empty());
    assert_eq!(rui.questions().await.len(), 1);

    // Nor after the next payment, however the bank writes the name.
    let next = alex.pays(&account, "BARBER", &[(0, 2_200)]).await;
    assert!(alex.questions().await.is_empty());
    let path = format!("/api/transactions/{}", next[0]);
    alex.does(Method::DELETE, &path, None).await;

    // Nobody else takes it back.
    rui.undo(answered.clone()).await;
    assert!(alex.questions().await.is_empty());
    alex.undo(answered).await;
    assert_eq!(alex.questions().await.len(), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_is_in_the_plan_is_not_suggested(pool: PgPool) {
    let app = server(pool);
    let (alex, _) = two_users(&app).await;
    let account = alex.account().await;
    let paid = alex.pays(&account, "Barber", &BARBER).await;
    let item = alex.add("/api/plan-items", barber("Barber")).await;
    // An item alone says nothing of who is paid for it.
    assert_eq!(alex.questions().await.len(), 1);
    let link = format!("/api/transactions/{}/plan-item", paid[0]);
    let to = |item: Value| Some(json!({ "plan_item_id": item }));
    alex.does(Method::PUT, &link, to(json!(item))).await;
    assert!(alex.questions().await.is_empty());

    // Said to be in no plan item, a payment can still be of a suggested one.
    alex.does(Method::PUT, &link, to(Value::Null)).await;
    let yes =
        json!({ "answer": "plan_item", "transaction_id": paid[0], "item": barber("Haircut") });
    let answered = alex.answer(&yes).await;
    assert_eq!(answered["planned_transaction_ids"], json!(paid));
    assert!(alex.questions().await.is_empty());
}
