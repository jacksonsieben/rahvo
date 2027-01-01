//! Transfers between a user's own accounts, against Postgres (see `db.rs` for
//! `DATABASE_URL`). How they are matched is tested in `rahvo-domain`; here, when
//! that happens, what the month and the list make of it, and what undoing does.

mod common;

use axum::{
    Router,
    http::{Method, StatusCode},
    routing::get,
};
use chrono::{Days, NaiveDate, Utc};
use common::{assert_error, call};
use rahvo_api::{AppState, app, https::Client, rates, transfers};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const MAIN: &str = "PT50000000000000000000001";
const EVERYDAY: &str = "PT50000000000000000000002";

fn day(ago: u64) -> NaiveDate {
    Utc::now().date_naive() - Days::new(ago)
}

struct User<'a> {
    app: &'a Router,
    pool: &'a PgPool,
    id: Uuid,
    cookie: String,
}

impl User<'_> {
    async fn try_to(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let answer = call(self.app, method, path, Some(&self.cookie), body).await;
        (answer.status, answer.body)
    }

    async fn does(&self, method: Method, path: &str, body: Option<Value>) -> Value {
        let (status, body) = self.try_to(method, path, body).await;
        assert!(status.is_success(), "{path}: {status} {body}");
        body
    }

    async fn get(&self, path: &str) -> Value {
        self.does(Method::GET, path, None).await
    }

    /// An account its bank fills in, known for the last 100 days.
    async fn synced(&self, name: &str, kind: &str, currency: &str, iban: Option<&str>) -> Uuid {
        sqlx::query_scalar(
            "WITH c AS (
                 INSERT INTO connections
                     (user_id, provider, institution, country, consent_expires_at)
                 VALUES ($1, 'enablebanking', 'Example Bank', 'PT', now() + interval '90 days')
                 RETURNING id)
             INSERT INTO accounts (user_id, name, kind, currency, by_hand, connection_id,
                                   provider_account_id, iban, history_start)
             SELECT $1, $2, $3, $4, false, id, id::text, $5, current_date - 100 FROM c
             RETURNING id",
        )
        .bind(self.id)
        .bind(name)
        .bind(kind)
        .bind(currency)
        .bind(iban)
        .fetch_one(self.pool)
        .await
        .unwrap()
    }

    /// What the bank reported, as a sync stores it, without its recompute.
    async fn sent(&self, account: Uuid, ago: u64, amount: i64, iban: Option<&str>) -> Uuid {
        sqlx::query_scalar(
            "INSERT INTO transactions (user_id, account_id, currency, source, provider_tx_id,
                                       booked_on, amount_minor, description, counterparty_iban)
             SELECT user_id, id, currency, 'import', gen_random_uuid()::text, $2, $3, 'Moved', $4
             FROM accounts WHERE id = $1 RETURNING id",
        )
        .bind(account)
        .bind(day(ago))
        .bind(amount)
        .bind(iban)
        .fetch_one(self.pool)
        .await
        .unwrap()
    }

    /// Has the server match again, as after a sync.
    async fn matched(&self) {
        sqlx::query("DELETE FROM transfer_passes WHERE user_id = $1")
            .bind(self.id)
            .execute(self.pool)
            .await
            .unwrap();
        transfers::recompute_stale(self.pool).await.unwrap();
    }

    async fn transaction(&self, id: Uuid) -> Value {
        let id = id.to_string();
        self.get("/api/transactions")
            .await
            .as_array()
            .unwrap()
            .iter()
            .find(|tx| tx["id"] == id.as_str())
            .unwrap_or_else(|| panic!("no transaction {id}"))
            .clone()
    }

    async fn flow(&self, id: Uuid) -> String {
        let tx = self.transaction(id).await;
        // The badge and the figure always agree.
        let moved = ["transfer", "saving"].contains(&tx["flow"].as_str().unwrap());
        assert_eq!(moved, !tx["transfer"].is_null(), "{tx}");
        tx["flow"].as_str().unwrap().to_owned()
    }

    async fn cascade(&self) -> Value {
        self.get(&format!("/api/month?today={}", day(0))).await["month"]["cascade"].clone()
    }

    async fn book(&self, account: Uuid, ago: u64, amount: i64) -> Uuid {
        let body = by_hand(account, ago, amount);
        id_of(
            &self
                .does(Method::POST, "/api/transactions", Some(body))
                .await,
        )
    }
}

fn by_hand(account: Uuid, ago: u64, amount: i64) -> Value {
    json!({
        "account_id": account,
        "booked_on": day(ago),
        "amount_minor": amount,
        "description": "Moved",
        "counterparty_name": "Alex Doe",
        "plan_item_id": null,
        "flow": null,
    })
}

fn id_of(body: &Value) -> Uuid {
    body["id"].as_str().unwrap().parse().unwrap()
}

fn server(pool: &PgPool) -> Router {
    let state = AppState::new(pool.clone());
    state.setup.set("K7QM-4TPA");
    app(state)
}

/// The admin, and a second user.
async fn two_users<'a>(app: &'a Router, pool: &'a PgPool) -> (User<'a>, User<'a>) {
    let setup = json!({
        "code": "k7qm 4tpa",
        "name": "Alex Doe",
        "email": "alex@example.com",
        "password": "a long admin passphrase",
    });
    let answer = call(app, Method::POST, "/api/setup", None, Some(setup)).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    let cookie = answer.session_cookie();
    let rui =
        json!({ "name": "Rui", "email": "rui@example.com", "password": "another long passphrase" });
    let made = call(app, Method::POST, "/api/users", Some(&cookie), Some(rui)).await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    let body = json!({ "email": "rui@example.com", "password": "another long passphrase" });
    let answer = call(app, Method::POST, "/api/session", None, Some(body)).await;
    let id = async |email: &str| -> Uuid {
        sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
            .bind(email)
            .fetch_one(pool)
            .await
            .unwrap()
    };
    (
        User {
            app,
            pool,
            id: id("alex@example.com").await,
            cookie,
        },
        User {
            app,
            pool,
            id: id("rui@example.com").await,
            cookie: answer.session_cookie(),
        },
    )
}

/// €500.00 from Main to Everyday today, each naming the other's IBAN.
async fn plain_case(alex: &User<'_>) -> (Uuid, Uuid) {
    let main = alex.synced("Main", "checking", "EUR", Some(MAIN)).await;
    let everyday = alex
        .synced("Everyday", "checking", "EUR", Some(EVERYDAY))
        .await;
    let debit = alex.sent(main, 0, -50_000, Some(EVERYDAY)).await;
    let credit = alex.sent(everyday, 0, 50_000, Some(MAIN)).await;
    (debit, credit)
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_month_ignores_a_transfer_and_undoing_brings_it_back(pool: PgPool) {
    let app = server(&pool);
    let (alex, rui) = two_users(&app, &pool).await;
    let (debit, credit) = plain_case(&alex).await;

    // Nobody matched them yet.
    let apart = alex.cascade().await;
    assert_eq!(apart["income_minor"], 50_000);
    assert_eq!(apart["unplanned_minor"], 50_000);

    alex.matched().await;
    let together = alex.cascade().await;
    assert_eq!(together["income_minor"], 0);
    assert_eq!(together["unplanned_minor"], 0);
    let shown = alex.transaction(debit).await;
    assert_eq!(shown["flow"], "transfer");
    assert_eq!(
        shown["transfer"],
        json!({
            "account_id": alex.transaction(credit).await["account_id"],
            "transaction_id": credit,
            "booked_on": day(0),
            "auto": true,
            "rule_id": null,
            "in_transit": false,
            "confidence_pct": 100,
        })
    );
    let other = alex.transaction(credit).await;
    assert_eq!(other["transfer"]["transaction_id"], debit.to_string());

    // Nobody else's.
    let path = format!("/api/transactions/{debit}/transfer");
    let (status, answer) = rui.try_to(Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_error(&answer, "not_found");

    // Undone from either side, it is income and expense again, and stays so.
    let path = format!("/api/transactions/{credit}/transfer");
    let undone = alex.does(Method::DELETE, &path, None).await;
    for _ in 0..2 {
        assert_eq!(alex.cascade().await, apart);
        assert_eq!(alex.flow(debit).await, "expense");
        assert_eq!(alex.flow(credit).await, "income");
        alex.matched().await;
    }
    let (status, _) = alex.try_to(Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "nothing is left to undo");

    let rejected = alex.get("/api/transfers/rejected").await;
    assert_eq!(rejected.as_array().unwrap().len(), 1);
    assert_eq!(rejected[0]["id"], undone["rejection_id"]);
    assert_eq!(rejected[0]["debit"]["id"], debit.to_string());
    assert_eq!(rejected[0]["credit"]["id"], credit.to_string());
    assert_eq!(rui.get("/api/transfers/rejected").await, json!([]));

    // Taking the "no" back finds the pair again.
    let path = format!(
        "/api/transfers/rejected/{}",
        undone["rejection_id"].as_str().unwrap()
    );
    let (status, _) = rui.try_to(Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    alex.does(Method::DELETE, &path, None).await;
    assert_eq!(alex.flow(debit).await, "transfer");
    assert_eq!(alex.cascade().await, together);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_recompute_changes_nothing_when_nothing_changed(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let (debit, _) = plain_case(&alex).await;
    alex.matched().await;
    let before = alex.get("/api/transactions").await;
    alex.matched().await;
    assert_eq!(alex.get("/api/transactions").await, before);

    // Up to date, there is nobody to do.
    assert_eq!(transfers::recompute_stale(&pool).await.unwrap(), 0);
    // An older matcher's work is done again.
    sqlx::query("UPDATE transfer_passes SET matcher_version = 0")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(transfers::recompute_stale(&pool).await.unwrap(), 2);

    // At once, too: each waits for the others.
    let path = format!("/api/transactions/{debit}/flow");
    let say = |flow: &str| alex.does(Method::PUT, &path, Some(json!({ "flow": flow })));
    tokio::join!(say("transfer"), say("transfer"), say("transfer"));
    assert_eq!(alex.flow(debit).await, "transfer");
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_the_user_says_wins(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let (debit, credit) = plain_case(&alex).await;
    alex.matched().await;

    // An expense after all: the other side is then alone.
    let path = format!("/api/transactions/{debit}/flow");
    let said = Some(json!({ "flow": "expense" }));
    alex.does(Method::PUT, &path, said).await;
    assert_eq!(alex.flow(debit).await, "expense");
    assert_eq!(alex.flow(credit).await, "income");
    let said = Some(json!({ "flow": "transfer" }));
    alex.does(Method::PUT, &path, said).await;
    assert_eq!(alex.flow(credit).await, "transfer");

    // The payment of a plan item.
    let item = json!({
        "type": "fixed", "name": "Rent", "amount_minor": 50_000, "due_day": 1,
        "applies_from": day(40),
    });
    let item = id_of(&alex.does(Method::POST, "/api/plan-items", Some(item)).await);
    let path = format!("/api/transactions/{debit}/plan-item");
    let link = Some(json!({ "plan_item_id": item }));
    alex.does(Method::PUT, &path, link).await;
    assert_eq!(alex.flow(credit).await, "income");
    let link = Some(json!({ "plan_item_id": null }));
    alex.does(Method::PUT, &path, link).await;
    assert_eq!(alex.flow(credit).await, "transfer");

    // A transfer the user made is left alone, and its sides are in no other.
    let elsewhere = alex.synced("Other", "checking", "EUR", None).await;
    let theirs = alex.sent(elsewhere, 3, 49_000, None).await;
    sqlx::query(
        "INSERT INTO transfers (user_id, debit_tx_id, credit_tx_id, source)
         VALUES ($1, $2, $3, 'user')",
    )
    .bind(alex.id)
    .bind(debit)
    .bind(theirs)
    .execute(&pool)
    .await
    .unwrap();
    alex.matched().await;
    let shown = alex.transaction(debit).await;
    assert_eq!(shown["transfer"]["transaction_id"], theirs.to_string());
    assert_eq!(shown["transfer"]["auto"], false);
    assert_eq!(alex.flow(credit).await, "income");
    // Undoing it rejects nothing: the pair found before is back.
    let path = format!("/api/transactions/{theirs}/transfer");
    let undone = alex.does(Method::DELETE, &path, None).await;
    assert_eq!(undone["rejection_id"], Value::Null);
    assert_eq!(alex.flow(credit).await, "transfer");
    assert_eq!(alex.flow(theirs).await, "income");
}

#[sqlx::test(migrations = "../../migrations")]
async fn into_savings_it_is_a_saving(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let (debit, credit) = plain_case(&alex).await;
    alex.matched().await;
    let account = alex.transaction(credit).await["account_id"].clone();
    let path = format!("/api/accounts/{}", account.as_str().unwrap());

    let savings = Some(json!({ "kind": "savings" }));
    alex.does(Method::PATCH, &path, savings).await;
    assert_eq!(alex.flow(debit).await, "saving");
    assert_eq!(alex.flow(credit).await, "saving");
    // Counted once, by the side that left.
    let cascade = alex.cascade().await;
    assert_eq!(cascade["saving_minor"], 50_000);
    assert_eq!(cascade["income_minor"], 0);
    assert_eq!(cascade["unplanned_minor"], 0);

    // Untracked, it is still synced: its side stays the other one.
    let untracked = Some(json!({ "tracked": false }));
    alex.does(Method::PATCH, &path, untracked).await;
    let shown = alex.transaction(debit).await;
    assert_eq!(shown["flow"], "saving");
    assert_eq!(shown["transfer"]["transaction_id"], credit.to_string());
    assert_eq!(shown["transfer"]["in_transit"], false);
}

/// Issue #130: "put aside each month", into an account. What goes into it is
/// the item done, and the item keeps the account it had in each period.
#[sqlx::test(migrations = "../../migrations")]
async fn a_saving_item_is_done_by_what_goes_into_its_account(pool: PgPool) {
    let app = server(&pool);
    let (alex, rui) = two_users(&app, &pool).await;
    let (debit, credit) = plain_case(&alex).await;
    alex.matched().await;
    let main = alex.transaction(debit).await["account_id"].clone();
    let jar = alex.transaction(credit).await["account_id"].clone();
    let path = format!("/api/accounts/{}", jar.as_str().unwrap());
    alex.does(Method::PATCH, &path, Some(json!({ "kind": "savings" })))
        .await;
    let today = format!("/api/month?today={}", day(0));
    let month = alex.get(&today).await["month"].clone();
    assert_eq!(month["cascade"]["saving_minor"], 50_000);
    assert_eq!(month["other_saving"][0]["id"], debit.to_string());

    let item = |kind: &str, account: &Value| {
        json!({
            "type": kind, "name": "Holiday", "amount_minor": 60_000, "due_day": null,
            "applies_from": day(400), "account_id": account,
        })
    };
    let plan = "/api/plan-items";
    // Only a saving goes into an account, only one that holds savings, only one's own.
    for (user, body, status, code) in [
        (
            &alex,
            item("fixed", &jar),
            StatusCode::BAD_REQUEST,
            "bad_request",
        ),
        (
            &alex,
            item("saving", &main),
            StatusCode::BAD_REQUEST,
            "account_not_savings",
        ),
        (
            &alex,
            item("saving", &json!(Uuid::max())),
            StatusCode::NOT_FOUND,
            "not_found",
        ),
        (
            &rui,
            item("saving", &jar),
            StatusCode::NOT_FOUND,
            "not_found",
        ),
    ] {
        let (got, answer) = user.try_to(Method::POST, plan, Some(body)).await;
        assert_eq!(got, status, "{answer}");
        assert_error(&answer, code);
    }

    // Tried first, then saved: the same figures, and nothing stored by the preview.
    let tried = alex
        .preview(json!({ "change": "add_plan_item", "item": item("saving", &jar) }))
        .await;
    let added = alex
        .does(Method::POST, plan, Some(item("saving", &jar)))
        .await;
    assert_eq!(added["versions"][0]["account_id"], jar);
    let id = added["id"].clone();
    let month = alex.get(&today).await["month"].clone();
    assert_eq!(tried["after"]["month"]["cascade"], month["cascade"]);
    // €500.00 of €600.00 saved: done, and it counts what was saved.
    let holiday = &month["items"][0];
    assert_eq!(holiday["id"], id);
    assert_eq!(holiday["status"], "paid");
    assert_eq!(holiday["actual_minor"], 50_000);
    assert_eq!(holiday["counted_minor"], 50_000);
    assert_eq!(holiday["payments"][0]["id"], debit.to_string());
    assert_eq!(month["cascade"]["saving_minor"], 50_000);
    assert_eq!(month["other_saving"], json!([]));
    let shown = alex.transaction(debit).await;
    assert_eq!(shown["category_item_id"], id);
    assert_eq!(shown["plan_item_id"], Value::Null);

    // From this period on, into Main's place: the jar's saving is no longer it.
    let versions = format!("/api/plan-items/{}/versions", id.as_str().unwrap());
    let moved = json!({
        "applies_from": month["period"]["start"], "name": "Holiday", "amount_minor": 60_000,
        "due_day": null,
        "active": true, "categories": [], "account_id": null,
    });
    alex.does(Method::POST, &versions, Some(moved)).await;
    let month = alex.get(&today).await["month"].clone();
    assert_eq!(month["items"][0]["status"], "due");
    assert_eq!(month["cascade"]["saving_minor"], 110_000);
    assert_eq!(month["other_saving"][0]["id"], debit.to_string());
    let listed = alex.get(plan).await;
    let versions = listed[0]["versions"].as_array().unwrap();
    assert_eq!(versions[0]["account_id"], jar);
    assert_eq!(versions[1]["account_id"], Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn money_on_its_way_counts_until_it_is_late(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let main = alex.synced("Main", "checking", "EUR", Some(MAIN)).await;
    alex.synced("Everyday", "checking", "EUR", Some(EVERYDAY))
        .await;
    let recent = alex.sent(main, 5, -50_000, Some(EVERYDAY)).await;
    let late = alex.sent(main, 6, -20_000, Some(EVERYDAY)).await;
    alex.matched().await;
    let shown = alex.transaction(recent).await;
    assert_eq!(shown["flow"], "transfer");
    assert_eq!(shown["transfer"]["in_transit"], true);
    assert_eq!(shown["transfer"]["confidence_pct"], 90);
    assert_eq!(alex.flow(late).await, "expense");
    let review: String = sqlx::query_scalar("SELECT review FROM transfers WHERE debit_tx_id = $1")
        .bind(late)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(review, "not_arrived");

    // The day after, the server looks again by itself.
    assert_eq!(transfers::recompute_stale(&pool).await.unwrap(), 0);
    sqlx::query("UPDATE transfer_passes SET ran_on = ran_on - 1")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(transfers::recompute_stale(&pool).await.unwrap(), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn nothing_is_on_its_way_to_an_account_no_longer_read(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let main = alex.synced("Main", "checking", "EUR", Some(MAIN)).await;
    let everyday = alex
        .synced("Everyday", "checking", "EUR", Some(EVERYDAY))
        .await;
    let sent = alex.sent(main, 6, -50_000, Some(EVERYDAY)).await;
    alex.matched().await;
    assert_eq!(alex.flow(sent).await, "expense", "late: it asks");
    let asked = alex.get("/api/review").await;
    assert_eq!(asked[0]["debit"]["id"], json!(sent), "{asked}");

    // A renewal left the account out.
    let share = "UPDATE accounts SET shared = $2 WHERE id = $1";
    let set = async |shared: bool| {
        sqlx::query(share)
            .bind(everyday)
            .bind(shared)
            .execute(&pool)
            .await
            .unwrap();
        alex.matched().await;
    };
    set(false).await;
    let shown = alex.transaction(sent).await;
    assert_eq!(shown["flow"], "transfer");
    assert_eq!(shown["transfer"]["in_transit"], false);
    set(true).await;
    assert_eq!(alex.flow(sent).await, "expense");

    // Its connection removed, and then its data: both match again by themselves.
    let connection: Uuid = sqlx::query_scalar("SELECT connection_id FROM accounts WHERE id = $1")
        .bind(everyday)
        .fetch_one(&pool)
        .await
        .unwrap();
    let path = format!("/api/connections/{connection}");
    alex.does(Method::DELETE, &path, None).await;
    assert_eq!(alex.get("/api/review").await, json!([]));
    let shown = alex.transaction(sent).await;
    assert_eq!(shown["flow"], "transfer");
    assert_eq!(shown["transfer"]["account_id"], json!(everyday));
    assert_eq!(shown["transfer"]["in_transit"], false);
    alex.does(Method::DELETE, &format!("{path}/data"), None)
        .await;
    assert_eq!(alex.flow(sent).await, "expense");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_account_without_a_bank_is_declared_by_its_iban(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let main = alex.synced("Main", "checking", "EUR", Some(MAIN)).await;
    let sent = alex.sent(main, 30, -50_000, Some(EVERYDAY)).await;
    alex.matched().await;
    assert_eq!(alex.flow(sent).await, "expense");

    let account = |iban: &str| {
        json!({
            "name": "Abroad", "kind": "checking", "currency": "EUR", "balance_minor": null,
            "iban": iban,
        })
    };
    let wrong = Some(account("not an IBAN"));
    let (status, answer) = alex.try_to(Method::POST, "/api/accounts", wrong).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_error(&answer, "iban_invalid");
    let spaced = Some(account("pt50 0000 0000 0000 0000 0000 2"));
    let made = alex.does(Method::POST, "/api/accounts", spaced).await;
    assert_eq!(made["iban"], EVERYDAY);
    let shown = alex.transaction(sent).await;
    assert_eq!(shown["flow"], "transfer");
    assert_eq!(shown["transfer"]["account_id"], made["id"]);
    assert_eq!(shown["transfer"]["confidence_pct"], 95);

    // "Not to that account": an expense again.
    let path = format!("/api/transactions/{sent}/transfer");
    alex.does(Method::DELETE, &path, None).await;
    assert_eq!(alex.flow(sent).await, "expense");
    let rejected = alex.get("/api/transfers/rejected").await;
    assert_eq!(rejected[0]["account_id"], made["id"]);
    assert_eq!(rejected[0]["credit"], Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_no_stays_when_a_transaction_is_written_again(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let main = alex.synced("Main", "checking", "EUR", Some(MAIN)).await;
    let cash =
        json!({ "name": "Cash", "kind": "checking", "currency": "EUR", "balance_minor": null });
    let cash = id_of(&alex.does(Method::POST, "/api/accounts", Some(cash)).await);
    // By name and amount only, it would be asked: 70 of the 85 it takes.
    let debit = alex.sent(main, 1, -6_000, None).await;
    let credit = alex.book(cash, 1, 6_000).await;
    let found = async |credit: Uuid| -> Option<String> {
        sqlx::query_scalar("SELECT review FROM transfers WHERE credit_tx_id = $1")
            .bind(credit)
            .fetch_optional(&pool)
            .await
            .unwrap()
    };
    assert_eq!(found(credit).await.as_deref(), Some("unsure"));
    assert_eq!(
        alex.flow(debit).await,
        "expense",
        "not until it is answered"
    );

    let path = format!("/api/transactions/{credit}/transfer");
    alex.does(Method::DELETE, &path, None).await;
    assert_eq!(found(credit).await, None);

    // Edited, deleted and brought back, it is the same one.
    let path = format!("/api/transactions/{credit}");
    let edited = by_hand(cash, 0, 6_000);
    let edited = id_of(&alex.does(Method::PUT, &path, Some(edited)).await);
    assert_eq!(found(edited).await, None);
    let path = format!("/api/transactions/{edited}");
    alex.does(Method::DELETE, &path, None).await;
    let path = format!("/api/transactions/{edited}/restore");
    let restored = id_of(&alex.does(Method::POST, &path, None).await);
    assert_eq!(found(restored).await, None);
    let rejected = alex.get("/api/transfers/rejected").await;
    assert_eq!(rejected[0]["credit"]["id"], restored.to_string());

    // Matched for sure, its history still tells only what the user did.
    let sure = json!({ "name": "Drawer", "kind": "checking", "currency": "EUR", "balance_minor": null, "iban": EVERYDAY });
    let drawer = id_of(&alex.does(Method::POST, "/api/accounts", Some(sure)).await);
    alex.sent(main, 1, -7_000, Some(EVERYDAY)).await;
    let arrived = alex.book(drawer, 1, 7_000).await;
    assert_eq!(alex.flow(arrived).await, "transfer");
    let path = format!("/api/transactions/{arrived}/history");
    let history = alex.get(&path).await;
    assert_eq!(history[0]["transaction"]["flow"], "income");
    assert_eq!(history[0]["transaction"]["transfer"], Value::Null);

    // The month's preview works out the same transfers as saving would, and
    // keeps nothing.
    let count = async || -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM transfers")
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    let before = count().await;
    let change = json!({ "change": "add_transaction", "transaction": by_hand(cash, 1, 6_000) });
    let path = format!("/api/month/preview?today={}", day(0));
    alex.does(Method::POST, &path, Some(change)).await;
    assert_eq!(count().await, before);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_name_in_the_profile_is_ones_own(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let main = alex.synced("Main", "checking", "EUR", Some(MAIN)).await;
    let cash =
        json!({ "name": "Cash", "kind": "checking", "currency": "EUR", "balance_minor": null });
    let cash = id_of(&alex.does(Method::POST, "/api/accounts", Some(cash)).await);
    let debit = alex.sent(main, 1, -6_000, None).await;
    alex.book(cash, 1, 6_000).await;
    let confidence = async || -> i32 {
        sqlx::query_scalar("SELECT confidence_pct FROM transfers WHERE debit_tx_id = $1")
            .bind(debit)
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    assert_eq!(confidence().await, 70);
    let name = Some(json!({ "name": "Somebody Else" }));
    alex.does(Method::PATCH, "/api/me", name).await;
    assert_eq!(confidence().await, 60);
}

/// An ECB with only these days.
async fn pretend_ecb(xml: String) -> String {
    let serve = |xml: String| get(move || async move { xml });
    let router = Router::new()
        .route("/eurofxref-hist.xml", serve(xml.clone()))
        .route("/eurofxref-hist-90d.xml", serve(xml));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    address
}

#[sqlx::test(migrations = "../../migrations")]
async fn across_currencies_the_central_banks_rate_decides(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let ecb = pretend_ecb(format!(
        r#"<Cube><Cube time="{}"><Cube currency="BRL" rate="6.2"/></Cube></Cube>"#,
        day(2)
    ))
    .await;
    let client = Client::default();
    let update = async || rates::update(&pool, &client, &ecb).await.unwrap();

    let euros = alex.synced("Euros", "checking", "EUR", None).await;
    assert_eq!(update().await, None, "one currency needs no rates");
    let reais = alex.synced("Reais", "checking", "BRL", None).await;
    let debit = alex.sent(euros, 1, -20_000, None).await;
    alex.sent(reais, 1, 123_640, None).await;
    alex.matched().await;
    let found = async || -> Vec<(i32, Option<String>)> {
        sqlx::query_as("SELECT confidence_pct, review FROM transfers WHERE debit_tx_id = $1")
            .bind(debit)
            .fetch_all(&pool)
            .await
            .unwrap()
    };
    assert_eq!(found().await, []);

    assert_eq!(update().await, Some(1));
    assert_eq!(transfers::recompute_stale(&pool).await.unwrap(), 1);
    assert_eq!(found().await, [(50, Some("unsure".to_owned()))]);
    // Nothing new was published: nothing to match again.
    assert_eq!(update().await, Some(0));
    assert_eq!(transfers::recompute_stale(&pool).await.unwrap(), 0);

    let error = rates::update(&pool, &client, &pretend_ecb("Not found".to_owned()).await).await;
    assert!(error.is_err());
}

/* ------------------------------------------------- the review queue */

impl User<'_> {
    async fn questions(&self) -> Vec<Value> {
        self.get("/api/review").await.as_array().unwrap().clone()
    }

    async fn answer(&self, answer: Value) -> Value {
        self.does(Method::POST, "/api/review/answers", Some(answer))
            .await
    }

    async fn take_back(&self, answered: Value) {
        self.does(Method::POST, "/api/review/undo", Some(answered))
            .await;
    }

    async fn rules(&self) -> Vec<Value> {
        self.get("/api/rules").await.as_array().unwrap().clone()
    }

    async fn preview(&self, change: Value) -> Value {
        let path = format!("/api/month/preview?today={}", day(0));
        self.does(Method::POST, &path, Some(change)).await
    }
}

/// A pair with nothing but its amount and day to tell.
async fn unsure(user: &User<'_>) -> (Uuid, Uuid, Uuid, Uuid) {
    let main = user.synced("Main", "checking", "EUR", Some(MAIN)).await;
    let wallet = user.synced("Wallet", "checking", "EUR", None).await;
    let debit = user.sent(main, 3, -5_000, None).await;
    let credit = user.sent(wallet, 3, 5_000, None).await;
    user.matched().await;
    (main, wallet, debit, credit)
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_yes_is_kept_and_its_rule_answers_the_next_one(pool: PgPool) {
    let app = server(&pool);
    let (alex, rui) = two_users(&app, &pool).await;
    let (main, wallet, debit, credit) = unsure(&alex).await;

    let asked = alex.questions().await;
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["question"], "pair");
    assert_eq!(asked[0]["ambiguous"], false);
    let choice = &asked[0]["choices"][0];
    assert_eq!(choice["debit"]["id"], debit.to_string());
    assert_eq!(choice["credit"]["account_id"], wallet.to_string());
    assert_eq!(choice["confidence_pct"], 60);
    let rule = json!({
        "account_id": main, "way": "out", "counterparty_iban": null, "description": "Moved",
        "to_account_id": wallet,
    });
    assert_eq!(choice["rule"], rule);
    assert_eq!(rui.questions().await, Vec::<Value>::new());
    // The honest state until then.
    assert_eq!(alex.flow(debit).await, "expense");
    // Early in a month, it came in the one before.
    let then = alex.get(&format!("/api/month?today={}", day(3))).await;
    assert_eq!(then["month"]["cascade"]["income_minor"], 5_000);

    let yes = json!({ "answer": "pair", "pairs": choice["pairs"], "rule": rule });
    // Trying it changes nothing.
    let tried = alex
        .preview(json!({ "change": "answer_review", "answer": yes }))
        .await;
    assert_eq!(tried["after"]["month"]["cascade"]["income_minor"], 0);
    assert_eq!(alex.questions().await.len(), 1);

    let (status, body) = rui
        .try_to(Method::POST, "/api/review/answers", Some(yes.clone()))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_error(&body, "question_gone");

    let answered = alex.answer(yes.clone()).await;
    assert_eq!(alex.flow(debit).await, "transfer");
    assert_eq!(alex.transaction(credit).await["transfer"]["auto"], false);
    assert_eq!(alex.questions().await.len(), 0);
    // Somebody answered already.
    let (status, body) = alex
        .try_to(Method::POST, "/api/review/answers", Some(yes))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_error(&body, "question_gone");

    // The next one is not asked about, and says which rule it was.
    let next = alex.sent(main, 1, -7_000, None).await;
    alex.sent(wallet, 0, 7_000, None).await;
    alex.matched().await;
    assert_eq!(alex.questions().await.len(), 0);
    let by_rule = alex.transaction(next).await;
    assert_eq!(by_rule["transfer"]["rule_id"], answered["rule_id"]);
    assert_eq!(by_rule["transfer"]["auto"], true);
    assert_eq!(alex.rules().await[0]["transfers"], 1);
    assert_eq!(rui.rules().await, Vec::<Value>::new());

    // Nobody else takes it back; the user takes all of it back.
    rui.take_back(answered.clone()).await;
    assert_eq!(alex.rules().await.len(), 1);
    alex.take_back(answered).await;
    assert_eq!(alex.rules().await.len(), 0);
    assert_eq!(alex.questions().await.len(), 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_no_is_kept_and_its_rule_too(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let (main, wallet, debit, _) = unsure(&alex).await;
    let none = alex.questions().await[0]["none"].clone();
    let never = json!({
        "account_id": main, "counterparty_iban": null, "description": "moved",
        "to_account_id": null,
    });
    let answered = alex
        .answer(json!({ "answer": "not_pair", "pairs": none, "rule": never }))
        .await;
    assert_eq!(alex.questions().await.len(), 0);
    assert_eq!(alex.flow(debit).await, "expense");
    let rejected = alex.get("/api/transfers/rejected").await;
    assert_eq!(rejected[0]["debit"]["description"], "Moved");

    alex.sent(main, 1, -7_000, None).await;
    alex.sent(wallet, 1, 7_000, None).await;
    alex.matched().await;
    assert_eq!(alex.questions().await.len(), 0);

    alex.take_back(answered).await;
    assert_eq!(alex.get("/api/transfers/rejected").await, json!([]));
    assert_eq!(alex.questions().await.len(), 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn money_that_never_arrived_is_answered(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let main = alex.synced("Main", "checking", "EUR", Some(MAIN)).await;
    let everyday = alex
        .synced("Everyday", "checking", "EUR", Some(EVERYDAY))
        .await;
    let debit = alex.sent(main, 20, -50_000, Some(EVERYDAY)).await;
    let credit = alex.sent(everyday, 5, 50_000, None).await;
    alex.matched().await;
    let asked = alex.questions().await;
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["question"], "not_arrived");
    assert_eq!(asked[0]["account_id"], everyday.to_string());
    assert_eq!(asked[0]["credits"][0]["id"], credit.to_string());

    // Later: on its way again, and that can be taken back.
    let wait = json!({ "answer": "wait", "transaction_id": debit });
    let waiting = alex.answer(wait.clone()).await;
    assert_eq!(alex.questions().await.len(), 0);
    assert_eq!(
        alex.transaction(debit).await["transfer"]["in_transit"],
        true
    );
    let (status, _) = alex
        .try_to(Method::POST, "/api/review/answers", Some(wait))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    alex.take_back(waiting).await;

    let elsewhere = alex
        .answer(json!({
            "answer": "elsewhere", "transaction_id": debit, "account_id": everyday,
        }))
        .await;
    assert_eq!(alex.questions().await.len(), 0);
    assert_eq!(alex.flow(debit).await, "expense");
    alex.take_back(elsewhere).await;

    let pair = json!({ "debit_transaction_id": debit, "credit_transaction_id": credit });
    alex.answer(json!({ "answer": "pair", "pairs": [pair], "rule": null }))
        .await;
    assert_eq!(alex.flow(credit).await, "transfer");
    assert_eq!(alex.questions().await.len(), 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_unknown_account_is_declared_or_not(pool: PgPool) {
    const UNKNOWN: &str = "PT50000000000000000001234";
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let main = alex.synced("Main", "checking", "EUR", Some(MAIN)).await;
    let debit: Uuid = sqlx::query_scalar(
        "INSERT INTO transactions (user_id, account_id, currency, source, provider_tx_id,
                                   booked_on, amount_minor, counterparty_name, counterparty_iban)
         VALUES ($1, $2, 'EUR', 'import', 'own', $3, -20000,
                 (SELECT name FROM users WHERE id = $1), $4) RETURNING id",
    )
    .bind(alex.id)
    .bind(main)
    .bind(day(2))
    .bind(UNKNOWN)
    .fetch_one(&pool)
    .await
    .unwrap();
    let asked = alex.questions().await;
    assert_eq!(asked[0]["question"], "own_account");
    assert_eq!(asked[0]["iban"], UNKNOWN);

    let no = alex
        .answer(json!({ "answer": "not_own_account", "iban": UNKNOWN }))
        .await;
    assert_eq!(alex.questions().await.len(), 0);
    let rejected = alex.get("/api/transfers/rejected").await;
    assert_eq!(rejected[0]["iban"], UNKNOWN);
    alex.take_back(no).await;
    assert_eq!(alex.questions().await.len(), 1);

    let declare = |iban: Value| {
        json!({ "answer": "own_account", "account": {
            "name": "Old savings", "kind": "savings", "currency": "EUR",
            "balance_minor": null, "iban": iban,
        }})
    };
    let (status, body) = alex
        .try_to(
            Method::POST,
            "/api/review/answers",
            Some(declare(Value::Null)),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_error(&body, "iban_invalid");
    let yes = alex.answer(declare(UNKNOWN.into())).await;
    assert_eq!(alex.questions().await.len(), 0);
    assert_eq!(alex.flow(debit).await, "saving");
    alex.take_back(yes).await;
    assert_eq!(alex.get("/api/accounts").await.as_array().unwrap().len(), 1);
    assert_eq!(alex.questions().await.len(), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn rules_are_changed_removed_and_left_out_of_one(pool: PgPool) {
    let app = server(&pool);
    let (alex, rui) = two_users(&app, &pool).await;
    let (main, wallet, debit, credit) = unsure(&alex).await;
    let rule = |to: Value, description: &str| {
        json!({
            "account_id": main, "counterparty_iban": null, "description": description,
            "to_account_id": to,
        })
    };
    let to_wallet = rule(wallet.to_string().into(), "Moved");
    let made = alex
        .does(Method::POST, "/api/rules", Some(to_wallet.clone()))
        .await;
    assert_eq!(made["transfers"], 1);
    let path = format!("/api/rules/{}", made["id"].as_str().unwrap());

    for (body, status, code) in [
        (
            rule(Value::Null, "MOVED"),
            StatusCode::CONFLICT,
            "rule_exists",
        ),
        (
            rule(Value::Null, "--"),
            StatusCode::BAD_REQUEST,
            "rule_invalid",
        ),
        (
            rule(main.to_string().into(), "Other"),
            StatusCode::BAD_REQUEST,
            "bad_request",
        ),
        (
            rule(Uuid::max().to_string().into(), "Other"),
            StatusCode::NOT_FOUND,
            "not_found",
        ),
    ] {
        let (got, answer) = alex.try_to(Method::POST, "/api/rules", Some(body)).await;
        assert_eq!(got, status, "{answer}");
        assert_error(&answer, code);
    }
    // Of another user, there is nothing: neither the rule nor its accounts.
    for (method, body) in [
        (Method::PUT, Some(to_wallet.clone())),
        (Method::DELETE, None),
    ] {
        let (status, _) = rui.try_to(method, &path, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    // "Not a transfer", this one only: the rule stays and leaves it alone.
    let undo = format!("/api/transactions/{debit}/transfer");
    // Tried in the month it came in: early in a month, the one before.
    let preview = format!("/api/month/preview?today={}", day(3));
    let change = json!({ "change": "undo_transfer", "id": debit });
    let tried = alex.does(Method::POST, &preview, Some(change)).await;
    assert_eq!(tried["after"]["month"]["cascade"]["income_minor"], 5_000);
    assert_eq!(alex.flow(debit).await, "transfer");
    alex.does(Method::DELETE, &undo, None).await;
    assert_eq!(alex.flow(credit).await, "income");
    assert_eq!(alex.rules().await[0]["transfers"], 0);
    assert_eq!(alex.questions().await.len(), 0);

    let other = alex.sent(main, 1, -7_000, None).await;
    alex.sent(wallet, 1, 7_000, None).await;
    alex.matched().await;
    assert_eq!(alex.flow(other).await, "transfer");
    // Changed, it says something else of all of them; removed, nothing.
    alex.does(Method::PUT, &path, Some(rule(Value::Null, "Moved")))
        .await;
    assert_eq!(alex.flow(other).await, "expense");
    alex.does(Method::DELETE, &path, None).await;
    assert_eq!(alex.questions().await.len(), 1);
    assert_eq!(alex.flow(other).await, "expense");
}

/* ------------------------------------------------------- said by hand */

/// A current account the bank fills in and savings it tells nothing about
/// (issue #105): €1,000.00 in PoupeUp today, by the user's word.
struct Savings {
    current: Uuid,
    poupeup: Uuid,
    put_aside: Uuid,
    taken_back: Uuid,
}

async fn savings(user: &User<'_>) -> Savings {
    let current = user.synced("Current", "checking", "EUR", Some(MAIN)).await;
    let made = user
        .does(
            Method::POST,
            &format!("/api/accounts?today={}", day(0)),
            Some(json!({
                "name": "PoupeUp", "kind": "checking", "currency": "EUR",
                "balance_minor": 100_000, "iban": null,
            })),
        )
        .await;
    let poupeup = id_of(&made);
    let put_aside = user.says(current, 0, -30_000, "TRF P PoupeUp Ferias").await;
    let taken_back = user.says(current, 0, 5_000, "TRF DE PoupeUp Ferias").await;
    user.matched().await;
    Savings {
        current,
        poupeup,
        put_aside,
        taken_back,
    }
}

impl User<'_> {
    /// [`User::sent`], with a description.
    async fn says(&self, account: Uuid, ago: u64, amount: i64, text: &str) -> Uuid {
        sqlx::query_scalar(
            "INSERT INTO transactions (user_id, account_id, currency, source, provider_tx_id,
                                       booked_on, amount_minor, description)
             SELECT user_id, id, currency, 'import', gen_random_uuid()::text, $2, $3, $4
             FROM accounts WHERE id = $1 RETURNING id",
        )
        .bind(account)
        .bind(day(ago))
        .bind(amount)
        .bind(text)
        .fetch_one(self.pool)
        .await
        .unwrap()
    }

    async fn balance(&self, account: Uuid) -> Value {
        let id = account.to_string();
        let accounts = self.get("/api/accounts").await;
        let mut all = accounts.as_array().unwrap().iter();
        let found = all.find(|one| one["id"] == id.as_str()).unwrap();
        found["balance_minor"].clone()
    }
}

fn between(transaction: Uuid, account: Uuid, rule: Value) -> Value {
    json!({
        "answer": "transfer", "transaction_id": transaction, "account_id": account,
        "rule": rule,
    })
}

fn rule_of(account: Uuid, way: &str, text: &str, with: Uuid) -> Value {
    json!({
        "account_id": account, "way": way, "counterparty_iban": null, "description": text,
        "to_account_id": with,
    })
}

#[sqlx::test(migrations = "../../migrations")]
async fn savings_the_bank_hides_are_said_to_be_transfers(pool: PgPool) {
    let app = server(&pool);
    let (alex, rui) = two_users(&app, &pool).await;
    let of = savings(&alex).await;
    // Nothing suspects them, so nothing is asked.
    assert_eq!(alex.questions().await.len(), 0);
    let apart = alex.cascade().await;
    assert_eq!(apart["income_minor"], 5_000);
    assert_eq!(apart["unplanned_minor"], 30_000);

    // Nobody else says it, nor of an account of nobody, nor of its own.
    let answers = "/api/review/answers";
    for (user, body, status) in [
        (
            &rui,
            between(of.put_aside, of.poupeup, Value::Null),
            StatusCode::NOT_FOUND,
        ),
        (
            &alex,
            between(of.put_aside, Uuid::max(), Value::Null),
            StatusCode::NOT_FOUND,
        ),
        (
            &alex,
            between(of.put_aside, of.current, Value::Null),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let (got, answer) = user.try_to(Method::POST, answers, Some(body)).await;
        assert_eq!(got, status, "{answer}");
    }

    let yes = between(of.put_aside, of.poupeup, Value::Null);
    let tried = alex
        .preview(json!({ "change": "answer_review", "answer": yes }))
        .await;
    assert_eq!(tried["after"]["month"]["cascade"]["unplanned_minor"], 0);
    let out = alex.answer(yes.clone()).await;
    let back = alex
        .answer(between(of.taken_back, of.poupeup, Value::Null))
        .await;
    for id in [of.put_aside, of.taken_back] {
        let shown = alex.transaction(id).await;
        assert_eq!(shown["flow"], "transfer");
        assert_eq!(shown["transfer"]["account_id"], of.poupeup.to_string());
        assert_eq!(shown["transfer"]["auto"], false);
        assert_eq!(shown["transfer"]["in_transit"], false);
    }
    let together = alex.cascade().await;
    assert_eq!(together["income_minor"], 0);
    assert_eq!(together["unplanned_minor"], 0);
    // It stays so when Rahvo matches again, and is said once.
    alex.matched().await;
    assert_eq!(alex.cascade().await, together);
    let (status, body) = alex.try_to(Method::POST, answers, Some(yes)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_error(&body, "question_gone");

    // Taken back as an answer, or as any transfer.
    alex.take_back(out).await;
    assert_eq!(alex.flow(of.put_aside).await, "expense");
    let path = format!("/api/transactions/{}/transfer", of.taken_back);
    let undone = alex.does(Method::DELETE, &path, None).await;
    assert_eq!(undone["rejection_id"], Value::Null);
    assert_eq!(alex.cascade().await, apart);
    assert_eq!(back["rule_id"], Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_rule_each_way_sorts_the_whole_history(pool: PgPool) {
    let app = server(&pool);
    let (alex, rui) = two_users(&app, &pool).await;
    let of = savings(&alex).await;
    let other_goal = alex
        .says(of.current, 60, -2_000, "TRF P PoupeUpCarro 0042")
        .await;
    let friend = alex.says(of.current, 3, -1_000, "TRF P Rui").await;

    // What a rule would go by; the account is still to be said.
    let path = format!("/api/transactions/{}/rule", of.taken_back);
    let offered = alex.get(&path).await;
    assert_eq!(
        offered,
        json!({
            "account_id": of.current, "way": "in", "counterparty_iban": null,
            "description": "TRF DE PoupeUp Ferias", "to_account_id": null,
        })
    );
    let (status, _) = rui.try_to(Method::GET, &path, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let add = |way: &'static str, text: &'static str| {
        let body = rule_of(of.current, way, text, of.poupeup);
        alex.does(Method::POST, "/api/rules", Some(body))
    };
    let out = add("out", "TRF P PoupeUp*").await;
    assert_eq!(out["way"], "out");
    assert_eq!(out["transfers"], 2);
    let back = add("in", "TRF DE PoupeUp*").await;
    assert_eq!(back["way"], "in");
    assert_eq!(back["transfers"], 1);
    for id in [of.put_aside, of.taken_back, other_goal] {
        assert_eq!(alex.flow(id).await, "transfer");
    }
    assert_eq!(alex.flow(friend).await, "expense");

    // The same words the other way are another rule; the same way, the same one.
    add("in", "TRF P PoupeUp*").await;
    let again = rule_of(of.current, "out", "trf p poupeup*", of.poupeup);
    let (status, body) = alex.try_to(Method::POST, "/api/rules", Some(again)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_error(&body, "rule_exists");

    // Turned around, it is about none of them.
    let path = format!("/api/rules/{}", back["id"].as_str().unwrap());
    let turned = rule_of(of.current, "out", "TRF DE PoupeUp*", of.poupeup);
    let changed = alex.does(Method::PUT, &path, Some(turned)).await;
    assert_eq!(changed["transfers"], 0);
    assert_eq!(alex.flow(of.taken_back).await, "income");
}

/// Savings kept by hand that gave back more than they took in the months Rahvo
/// has (issue #123): what was in them before is spent, and it is money taken
/// from savings, not a deficit carried month after month.
#[sqlx::test(migrations = "../../migrations")]
async fn money_back_from_savings_kept_by_hand_is_taken_from_savings(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let current = alex.synced("Current", "checking", "EUR", Some(MAIN)).await;
    let made = alex
        .does(
            Method::POST,
            &format!("/api/accounts?today={}", day(0)),
            Some(json!({
                "name": "PoupeUp", "kind": "checking", "currency": "EUR",
                "balance_minor": 100_000, "iban": null,
            })),
        )
        .await;
    let poupeup = id_of(&made);
    // All of it months before this one: €200.00 earned and put aside, €500.00
    // taken back and spent.
    alex.says(current, 80, 20_000, "Salary").await;
    alex.says(current, 80, -20_000, "TRF P PoupeUp Ferias")
        .await;
    let back = alex
        .says(current, 80, 50_000, "TRF DE PoupeUp Ferias")
        .await;
    alex.says(current, 80, -50_000, "New sofa").await;
    alex.matched().await;
    let carried = async || alex.cascade().await["carried_minor"].clone();
    // As money spent and received, last month ends even.
    assert_eq!(carried().await, 0);

    for (way, text) in [("out", "TRF P PoupeUp*"), ("in", "TRF DE PoupeUp*")] {
        let body = rule_of(current, way, text, poupeup);
        alex.does(Method::POST, "/api/rules", Some(body)).await;
    }
    // A checking account of one's own: it only moved, both ways, and the sofa
    // was paid with nothing that came in.
    assert_eq!(alex.flow(back).await, "transfer");
    assert_eq!(carried().await, -30_000);

    // Said to be savings, what went in is saved and what came back is taken
    // from savings: nothing is carried that wasn't spent beyond what came in.
    let path = format!("/api/accounts/{poupeup}");
    alex.does(Method::PATCH, &path, Some(json!({ "kind": "savings" })))
        .await;
    assert_eq!(carried().await, 0);
    let then = alex.get(&format!("/api/month?today={}", day(80))).await;
    let cascade = &then["month"]["cascade"];
    assert_eq!(cascade["income_minor"], 20_000);
    assert_eq!(cascade["taken_from_savings_minor"], 50_000);
    assert_eq!(cascade["saving_minor"], -30_000);
    assert_eq!(cascade["free_now_minor"], 0);
    assert_eq!(
        then["month"]["taken_from_savings"][0]["id"],
        back.to_string()
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn said_with_a_rule_and_undone_it_is_no_transfer(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let of = savings(&alex).await;
    let later = alex
        .says(of.current, 0, -4_000, "TRF P PoupeUp Ferias")
        .await;
    let rule = rule_of(of.current, "out", "TRF P PoupeUp*", of.poupeup);
    let said = alex.answer(between(of.put_aside, of.poupeup, rule)).await;
    assert_eq!(alex.rules().await[0]["transfers"], 1);
    assert_eq!(alex.flow(later).await, "transfer");

    // The rule doesn't say it again at once.
    let path = format!("/api/transactions/{}/transfer", of.put_aside);
    let undone = alex.does(Method::DELETE, &path, None).await;
    assert_eq!(alex.flow(of.put_aside).await, "expense");
    assert_eq!(alex.flow(later).await, "transfer");
    // Said again, the "no" is no longer so.
    alex.answer(between(of.put_aside, of.poupeup, Value::Null))
        .await;
    assert_eq!(alex.flow(of.put_aside).await, "transfer");
    alex.does(Method::DELETE, &path, None).await;
    assert_eq!(alex.flow(of.put_aside).await, "expense");
    let no = undone["rejection_id"].as_str().unwrap();
    alex.does(
        Method::DELETE,
        &format!("/api/transfers/rejected/{no}"),
        None,
    )
    .await;
    assert_eq!(alex.flow(of.put_aside).await, "transfer");

    alex.take_back(said).await;
    assert_eq!(alex.flow(later).await, "expense");
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_other_side_joins_what_was_said(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let main = alex.synced("Main", "checking", "EUR", Some(MAIN)).await;
    let wallet = alex.synced("Wallet", "checking", "EUR", None).await;
    let debit = alex.sent(main, 3, -5_000, None).await;
    alex.answer(between(debit, wallet, Value::Null)).await;
    let alone = alex.transaction(debit).await;
    assert_eq!(alone["transfer"]["account_id"], wallet.to_string());
    assert_eq!(alone["transfer"]["transaction_id"], Value::Null);

    // The bank brings it later: one movement, and no question about it.
    let credit = alex.sent(wallet, 2, 5_000, None).await;
    alex.matched().await;
    assert_eq!(alex.questions().await.len(), 0);
    let shown = alex.transaction(debit).await;
    assert_eq!(shown["transfer"]["transaction_id"], credit.to_string());
    assert_eq!(alex.flow(credit).await, "transfer");
    alex.matched().await;
    assert_eq!(alex.transaction(debit).await, shown);

    // Neither can be answered about as if it were free.
    let pair = json!({ "debit_transaction_id": debit, "credit_transaction_id": credit });
    let (status, body) = alex
        .try_to(
            Method::POST,
            "/api/review/answers",
            Some(json!({ "answer": "pair", "pairs": [pair], "rule": null })),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_error(&body, "question_gone");

    // Undone from the side that was found, it is undone.
    let path = format!("/api/transactions/{credit}/transfer");
    alex.does(Method::DELETE, &path, None).await;
    assert_eq!(alex.flow(debit).await, "expense");
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_moved_changes_the_balance_of_an_account_kept_by_hand(pool: PgPool) {
    let app = server(&pool);
    let (alex, _) = two_users(&app, &pool).await;
    let of = savings(&alex).await;
    assert_eq!(alex.balance(of.poupeup).await, 100_000);
    // Moved by the day the balance was given, it is in it already.
    alex.answer(between(of.put_aside, of.poupeup, Value::Null))
        .await;
    assert_eq!(alex.balance(of.poupeup).await, 100_000);

    // Given ten days ago, it isn't.
    sqlx::query(
        "INSERT INTO accounts (user_id, name, kind, currency)
         VALUES ($1, 'Older', 'savings', 'EUR')",
    )
    .bind(alex.id)
    .execute(&pool)
    .await
    .unwrap();
    let older: Uuid = sqlx::query_scalar(
        "INSERT INTO balance_snapshots
             (user_id, account_id, source, amount_minor, currency, reference_date)
         SELECT $1, id, 'manual', 100000, 'EUR', $2 FROM accounts
         WHERE user_id = $1 AND name = 'Older' RETURNING account_id",
    )
    .bind(alex.id)
    .bind(day(10))
    .fetch_one(&pool)
    .await
    .unwrap();
    let path = format!("/api/transactions/{}/transfer", of.put_aside);
    alex.does(Method::DELETE, &path, None).await;
    alex.answer(between(of.put_aside, older, Value::Null)).await;
    assert_eq!(alex.flow(of.put_aside).await, "saving");
    assert_eq!(alex.balance(older).await, 130_000);
    alex.answer(between(of.taken_back, older, Value::Null))
        .await;
    assert_eq!(alex.flow(of.taken_back).await, "transfer");
    assert_eq!(alex.balance(older).await, 125_000);

    // Written there too, it is the other side and counts once.
    let written = alex.book(older, 0, 30_000).await;
    assert_eq!(alex.balance(older).await, 125_000);
    let shown = alex.transaction(of.put_aside).await;
    assert_eq!(shown["transfer"]["transaction_id"], written.to_string());
    // Deleted, what was said is still so.
    let path = format!("/api/transactions/{written}");
    alex.does(Method::DELETE, &path, None).await;
    assert_eq!(alex.flow(of.put_aside).await, "saving");
    assert_eq!(alex.balance(older).await, 125_000);
}

#[sqlx::test(migrations = "../../migrations")]
async fn said_to_be_another_account_it_says_no_to_what_was_offered(pool: PgPool) {
    let app = server(&pool);
    let (alex, rui) = two_users(&app, &pool).await;
    let (_, wallet, debit, credit) = unsure(&alex).await;
    let made = alex
        .does(
            Method::POST,
            &format!("/api/accounts?today={}", day(0)),
            Some(json!({
                "name": "Savings", "kind": "savings", "currency": "EUR",
                "balance_minor": 0, "iban": null,
            })),
        )
        .await;
    let savings = id_of(&made);
    let asked = alex.questions().await;
    assert_eq!(asked.len(), 1);
    let offered = asked[0]["none"].clone();
    let elsewhere = |to: Uuid, pairs: Value| {
        json!({
            "answer": "transfer", "transaction_id": debit, "account_id": to, "rule": null,
            "not_pairs": pairs,
        })
    };

    // Only pairs of the transaction, and of nobody else.
    let answers = "/api/review/answers";
    let strange = json!([{ "debit_transaction_id": Uuid::max(), "credit_transaction_id": credit }]);
    for (user, body, status) in [
        (&alex, elsewhere(savings, strange), StatusCode::BAD_REQUEST),
        (
            &rui,
            elsewhere(savings, offered.clone()),
            StatusCode::CONFLICT,
        ),
    ] {
        let (got, answer) = user.try_to(Method::POST, answers, Some(body)).await;
        assert_eq!(got, status, "{answer}");
    }

    let said = alex.answer(elsewhere(savings, offered.clone())).await;
    assert_eq!(said["rejection_ids"].as_array().unwrap().len(), 1);
    let shown = alex.transaction(debit).await;
    assert_eq!(shown["transfer"]["account_id"], savings.to_string());
    assert_eq!(alex.flow(credit).await, "income");
    assert_eq!(alex.questions().await.len(), 0);
    assert_eq!(
        alex.get("/api/transfers/rejected")
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // "Not a transfer" later: the pair offered is still no.
    let path = format!("/api/transactions/{debit}/transfer");
    alex.does(Method::DELETE, &path, None).await;
    assert_eq!(alex.flow(debit).await, "expense");
    assert_eq!(alex.questions().await.len(), 0);

    // Taken back as an answer, the question is back as it was.
    alex.take_back(said).await;
    assert_eq!(alex.get("/api/transfers/rejected").await, json!([]));
    assert_eq!(alex.questions().await.len(), 1);

    // To the account the credit is in, the credit may still be the other side.
    let there = alex.answer(elsewhere(wallet, offered)).await;
    assert_eq!(there["rejection_ids"], json!([]));
    assert_eq!(alex.flow(debit).await, "transfer");
}
