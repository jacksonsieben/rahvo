//! What gives a transaction its category when the user doesn't: their rules and
//! Rahvo's suggestions, against Postgres (see `db.rs` for `DATABASE_URL`). How
//! each is worked out is tested in `rahvo-domain`; here, what is stored, asked,
//! tried and taken back.

mod common;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use common::{assert_error, call};
use rahvo_api::{AppState, app, transfers};
use serde_json::{Value, json};
use sqlx::PgPool;

const TODAY: &str = "today=2026-12-18";
const IBAN: &str = "PT50000000000000000000001";

struct User<'a> {
    app: &'a Router,
    pool: &'a PgPool,
    cookie: String,
    account: String,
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

    async fn post(&self, path: &str, body: Value) -> Value {
        self.does(Method::POST, path, Some(body)).await
    }

    async fn put(&self, path: &str, body: Value) -> Value {
        self.does(Method::PUT, path, Some(body)).await
    }

    async fn refused(&self, method: Method, path: &str, body: Value, code: &str) {
        let (status, answer) = self.try_to(method, path, Some(body)).await;
        assert!(status.is_client_error(), "{path}: {status} {answer}");
        assert_error(&answer, code);
    }

    /// A transaction as a bank reports it.
    async fn bank(&self, on: &str, amount: i64, name: &str, more: Value) -> String {
        let id: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO transactions (user_id, account_id, currency, source, provider_tx_id,
                                       booked_on, amount_minor, description, counterparty_name,
                                       counterparty_iban, raw)
             SELECT user_id, id, currency, 'import', gen_random_uuid()::text, $2::date, $3,
                    'Card payment', $4, $5,
                    jsonb_build_object('transaction',
                                       jsonb_build_object('merchant_category_code', $6::text,
                                                          'transaction_date', $7::text))
             FROM accounts WHERE id = $1::uuid RETURNING id",
        )
        .bind(&self.account)
        .bind(on)
        .bind(amount)
        .bind(name)
        .bind(more["iban"].as_str())
        .bind(more["code"].as_str())
        .bind(more["bought"].as_str())
        .fetch_one(self.pool)
        .await
        .unwrap();
        id.to_string()
    }

    async fn paid(&self, on: &str, amount: i64, name: &str) -> String {
        self.bank(on, amount, name, json!({})).await
    }

    /// Has the server work it all out again, as after a sync.
    async fn synced(&self) {
        sqlx::query("UPDATE transfer_passes SET suggester_version = 0")
            .execute(self.pool)
            .await
            .unwrap();
        assert!(transfers::recompute_stale(self.pool).await.unwrap() > 0);
    }

    async fn the(&self, id: &str) -> Value {
        let listed = self.get("/api/transactions").await;
        let mut found = listed.as_array().unwrap().iter();
        found.find(|tx| tx["id"] == id).unwrap().clone()
    }

    async fn category(&self, id: &str) -> Value {
        self.the(id).await["category"].clone()
    }

    async fn choose(&self, id: &str, category: Value, rule: Value) -> Value {
        let body = json!({ "category": category, "rule": rule });
        self.put(&format!("/api/transactions/{id}/category"), body)
            .await
    }

    async fn rules(&self) -> Vec<Value> {
        let rules = self.get(&format!("/api/category-rules?{TODAY}")).await;
        rules.as_array().unwrap().clone()
    }

    async fn rule(&self, when: Value, category: &str) -> String {
        let body = json!({ "when": when, "category": category });
        let made = self.post("/api/category-rules", body).await;
        made["id"].as_str().unwrap().to_owned()
    }

    async fn questions(&self) -> Vec<Value> {
        let asked = self.get("/api/review/categories").await;
        asked.as_array().unwrap().clone()
    }

    async fn preview(&self, change: Value) -> Value {
        self.post(&format!("/api/category-rules/preview?{TODAY}"), change)
            .await
    }
}

fn payee(name: &str) -> Value {
    json!({ "payee": name })
}

fn server(pool: &PgPool) -> Router {
    let state = AppState::new(pool.clone());
    state.setup.set("K7QM-4TPA");
    app(state)
}

async fn with_account<'a>(app: &'a Router, pool: &'a PgPool, cookie: String) -> User<'a> {
    let mut user = User {
        app,
        pool,
        cookie,
        account: String::new(),
    };
    let account = json!({ "name": "Main", "kind": "checking", "currency": "EUR" });
    let made = user.post("/api/accounts", account).await;
    user.account = made["id"].as_str().unwrap().to_owned();
    user
}

async fn alex<'a>(app: &'a Router, pool: &'a PgPool) -> User<'a> {
    let setup = json!({
        "code": "k7qm 4tpa", "name": "Alex Doe", "email": "alex@example.com",
        "password": "a long admin passphrase",
    });
    let answer = call(app, Method::POST, "/api/setup", None, Some(setup)).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    with_account(app, pool, answer.session_cookie()).await
}

async fn rui<'a>(admin: &User<'a>) -> User<'a> {
    let password = "another long passphrase";
    let new = json!({ "name": "Rui", "email": "rui@example.com", "password": password });
    admin.post("/api/users", new).await;
    let body = json!({ "email": "rui@example.com", "password": password });
    let answer = call(admin.app, Method::POST, "/api/session", None, Some(body)).await;
    with_account(admin.app, admin.pool, answer.session_cookie()).await
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_choice_can_keep_a_rule_for_the_ones_like_it(pool: PgPool) {
    let app = server(&pool);
    let alex = alex(&app, &pool).await;
    let old = alex.paid("2026-11-10", -900, "Bolt").await;
    let mine = alex.paid("2026-11-12", -700, "Bolt").await;
    let new = alex.paid("2026-12-10", -800, "BOLT, Lda").await;
    alex.choose(&mine, json!("leisure"), Value::Null).await;

    let offers = format!("/api/transactions/{new}/category-rules");
    let offers = alex.get(&offers).await;
    assert_eq!(offers[0]["payee"], "BOLT, Lda");
    assert_eq!(offers[1]["description"], "Card payment");

    // Tried first: nothing is kept.
    let change = json!({
        "change": "categorise", "transaction_ids": [new], "category": "transport",
        "rule": offers[0],
    });
    let tried = alex.preview(change).await;
    assert_eq!(tried["transactions"], 1);
    assert_eq!(
        tried["moves"],
        json!([{ "from": null, "to": "transport", "transactions": 1 }])
    );
    assert_eq!(tried["closed"].as_array().unwrap().len(), 1);
    assert_eq!(tried["closed"][0]["month"], "2026-11-01");
    assert_eq!(tried["closed"][0]["transactions"], 1);
    assert!(alex.rules().await.is_empty());
    assert_eq!(alex.category(&old).await, Value::Null);

    let done = alex
        .choose(&new, json!("transport"), offers[0].clone())
        .await;
    assert_eq!(done["others"], 1);
    assert_eq!(done["before"][0]["category"], Value::Null);
    assert_eq!(done["rule"]["was"], Value::Null);
    let set = alex.the(&old).await;
    assert_eq!(set["category"], "transport");
    assert_eq!(set["category_rule_id"], done["rule"]["id"]);
    assert_eq!(alex.the(&new).await["category_rule_id"], Value::Null);
    // The user's own word stays.
    assert_eq!(alex.category(&mine).await, "leisure");
    let rules = alex.rules().await;
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["transactions"], 1);
    assert_eq!(rules[0]["closed_transactions"], 1);

    // One that comes later has it too.
    let next = alex.paid("2026-12-15", -650, "Bolt").await;
    alex.synced().await;
    assert_eq!(alex.category(&next).await, "transport");

    // The same rule with another category is changed, not added.
    let again = alex.choose(&new, json!("travel"), payee("bolt")).await;
    assert_eq!(again["rule"]["was"], "transport");
    assert_eq!(alex.category(&old).await, "travel");
    assert_eq!(alex.rules().await.len(), 1);

    for done in [again, done] {
        alex.post("/api/transactions/category/undo", done).await;
    }
    assert!(alex.rules().await.is_empty());
    for id in [&old, &new, &next] {
        assert_ne!(alex.the(id).await["category"], "transport");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_first_rule_that_fits_decides(pool: PgPool) {
    let app = server(&pool);
    let alex = alex(&app, &pool).await;
    let ride = alex.paid("2026-12-10", -900, "Bolt").await;
    let meal = alex.paid("2026-12-11", -2_500, "Bolt").await;
    let above = json!({
        "payee": "Bolt",
        "amount": { "currency": "EUR", "above_minor": 1_500, "below_minor": null },
    });
    let wide = alex.rule(payee("Bolt"), "transport").await;
    let late = alex.rule(above.clone(), "eating_out").await;
    assert_eq!(alex.category(&meal).await, "transport");
    let rules = alex.rules().await;
    assert_eq!(rules[1]["transactions"], 0);
    assert_eq!(rules[1]["overtaken"], 1);

    let order = "/api/category-rules/order";
    let tried = alex
        .preview(json!({ "change": "order", "ids": [late, wide] }))
        .await;
    assert_eq!(
        tried["moves"],
        json!([{ "from": "transport", "to": "eating_out", "transactions": 1 }])
    );
    alex.put(order, json!({ "ids": [late, wide] })).await;
    assert_eq!(alex.category(&meal).await, "eating_out");
    assert_eq!(alex.category(&ride).await, "transport");
    for ids in [json!([late]), json!([late, late]), json!([])] {
        alex.refused(Method::PUT, order, json!({ "ids": ids }), "rules_changed")
            .await;
    }

    // Deleting one gives its transactions to the next; it comes back in place.
    let path = format!("/api/category-rules/{late}");
    let tried = alex
        .preview(json!({ "change": "delete", "id": late }))
        .await;
    assert_eq!(tried["transactions"], 1);
    alex.does(Method::DELETE, &path, None).await;
    assert_eq!(alex.category(&meal).await, "transport");
    alex.refused(Method::DELETE, &path, json!({}), "not_found")
        .await;
    let again = json!({ "when": above, "category": "eating_out" });
    alex.post("/api/category-rules?at=0", again).await;
    assert_eq!(alex.category(&meal).await, "eating_out");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_narrower_rule_can_keep_the_rest(pool: PgPool) {
    let app = server(&pool);
    let alex = alex(&app, &pool).await;
    let ride = alex.paid("2026-11-10", -900, "Bolt").await;
    let meal = alex.paid("2026-12-11", -2_500, "Bolt").await;
    let id = alex.rule(payee("Bolt"), "transport").await;
    let rule = json!({
        "when": {
            "payee": "Bolt",
            "amount": { "currency": "EUR", "above_minor": 1_500, "below_minor": null },
        },
        "category": "eating_out",
    });
    let try_it =
        |keep: bool| json!({ "change": "change", "id": id, "rule": rule, "keep_rest": keep });
    let alone = alex.preview(try_it(false)).await;
    assert_eq!(alone["narrows"], true);
    assert_eq!(alone["transactions"], 2);
    assert_eq!(alone["closed"][0]["transactions"], 1);
    let kept = alex.preview(try_it(true)).await;
    assert_eq!(kept["transactions"], 1);
    assert_eq!(kept["closed"], json!([]));

    let path = format!("/api/category-rules/{id}");
    let saved = alex
        .put(&path, json!({ "rule": rule, "keep_rest": true }))
        .await;
    assert_eq!(alex.category(&ride).await, "transport");
    assert_eq!(alex.category(&meal).await, "eating_out");
    let rules = alex.rules().await;
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0]["id"], id.as_str());
    assert_eq!(rules[1]["id"], saved["rest_id"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_rule_has_to_make_sense(pool: PgPool) {
    let app = server(&pool);
    let alex = alex(&app, &pool).await;
    let rui = rui(&alex).await;
    let salary_out = json!({ "payee": "Bolt", "side": "out" });
    let amount = |above: i64, below: i64| json!({ "amount": { "currency": "EUR", "above_minor": above, "below_minor": below } });
    for (when, category, code) in [
        (json!({}), "transport", "rule_empty"),
        (json!({ "side": "out" }), "transport", "rule_empty"),
        (json!({ "description": "a1" }), "transport", "rule_invalid"),
        (amount(500, 500), "transport", "amount_invalid"),
        (
            json!({ "days": { "from": 1, "to": 32 } }),
            "transport",
            "rule_days_invalid",
        ),
        (salary_out, "salary", "category_wrong_kind"),
        (payee("Bolt"), "nothing", "not_found"),
        (
            json!({ "account_id": rui.account }),
            "transport",
            "not_found",
        ),
    ] {
        let body = json!({ "when": when, "category": category });
        alex.refused(Method::POST, "/api/category-rules", body, code)
            .await;
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_sure_suggestion_counts_and_another_is_asked(pool: PgPool) {
    let app = server(&pool);
    let alex = alex(&app, &pool).await;
    let iban = json!({ "iban": IBAN });
    for on in ["2026-11-03", "2026-11-04", "2026-11-05"] {
        let id = alex.bank(on, -1_000, "Market", iban.clone()).await;
        alex.choose(&id, json!("groceries"), Value::Null).await;
    }
    let sure = alex.bank("2026-12-05", -1_000, "Market", iban).await;
    let cafe = alex
        .bank("2026-12-06", -400, "Blue Cafe", json!({ "code": "5814" }))
        .await;
    alex.synced().await;

    let found = alex.the(&sure).await;
    assert_eq!(found["category"], "groceries");
    assert_eq!(
        found["suggestion"],
        json!({
            "category": "groceries", "confidence_pct": 90, "accepted": true, "reason": "iban",
            "similar": 3,
        })
    );
    // Not sure enough: it is still without a category everywhere.
    let asked = alex.the(&cafe).await;
    assert_eq!(asked["category"], Value::Null);
    assert_eq!(asked["suggestion"]["category"], "eating_out");
    assert_eq!(asked["suggestion"]["accepted"], false);
    let month = alex.get(&format!("/api/month?{TODAY}")).await;
    let shown = |id: &str| {
        let unplanned = month["month"]["unplanned"].as_array().unwrap();
        unplanned.iter().find(|tx| tx["id"] == id).unwrap()["category"].clone()
    };
    assert_eq!(shown(&sure), "groceries");
    assert_eq!(shown(&cafe), Value::Null);
    let without = alex.get("/api/transactions?category=none").await;
    assert_eq!(without.as_array().unwrap().len(), 1);

    let questions = alex.questions().await;
    assert_eq!(questions.len(), 1);
    assert_eq!(questions[0]["transactions"][0]["id"], cafe.as_str());
    assert_eq!(questions[0]["suggestion"]["confidence_pct"], 50);

    // Hidden, it isn't suggested; and what the user takes away comes back as
    // what Rahvo thinks.
    let hide = "/api/categories/eating_out/hide";
    alex.does(Method::POST, hide, None).await;
    assert_eq!(alex.the(&cafe).await["suggestion"], Value::Null);
    alex.choose(&sure, json!("shopping"), Value::Null).await;
    assert_eq!(alex.the(&sure).await["suggestion"], Value::Null);
    alex.choose(&sure, Value::Null, Value::Null).await;
    assert_eq!(alex.category(&sure).await, "groceries");
}

/// The month doesn't see it, so nothing is asked (spec 08).
#[sqlx::test(migrations = "../../migrations")]
async fn what_moves_inside_an_investment_account_is_not_asked_about(pool: PgPool) {
    let app = server(&pool);
    let alex = alex(&app, &pool).await;
    let account = json!({ "name": "Broker", "kind": "investment", "currency": "EUR" });
    let made = alex.post("/api/accounts", account).await;
    let broker = User {
        app: &app,
        pool: &pool,
        cookie: alex.cookie.clone(),
        account: made["id"].as_str().unwrap().to_owned(),
    };
    broker.paid("2026-12-10", 1_640, "Dividend").await;
    broker.paid("2026-12-11", -70, "Fee").await;
    alex.paid("2026-12-12", -350, "Kiosk").await;
    alex.synced().await;
    let questions = alex.questions().await;
    assert_eq!(questions.len(), 1);
    assert_eq!(questions[0]["rules"][0]["payee"], "Kiosk");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_card_purchase_goes_by_the_day_it_was_made_and_a_refund_is_an_expense(pool: PgPool) {
    let app = server(&pool);
    let alex = alex(&app, &pool).await;
    let account = json!({ "name": "Gold", "kind": "credit_card", "currency": "EUR" });
    let made = alex.post("/api/accounts", account).await;
    let gold = User {
        app: &app,
        pool: &pool,
        cookie: alex.cookie.clone(),
        account: made["id"].as_str().unwrap().to_owned(),
    };
    let bought = json!({ "bought": "2026-11-30" });
    let shoes = gold.bank("2026-12-02", -6_000, "Shoe shop", bought).await;
    let back = gold.paid("2026-12-10", 1_500, "Shoe shop").await;
    let when = json!({ "payee": "Shoe shop", "days": { "from": 28, "to": 31 } });
    alex.rule(when, "shopping").await;
    assert_eq!(alex.category(&shoes).await, "shopping");

    let questions = alex.questions().await;
    assert_eq!(questions.len(), 1);
    assert_eq!(questions[0]["kind"], "expense");
    assert_eq!(questions[0]["transactions"][0]["id"], back.as_str());
    alex.choose(&back, json!("shopping"), Value::Null).await;
    assert_eq!(alex.category(&back).await, "shopping");
}

#[sqlx::test(migrations = "../../migrations")]
async fn one_answer_covers_a_payee(pool: PgPool) {
    let app = server(&pool);
    let alex = alex(&app, &pool).await;
    let kiosk = [
        alex.paid("2026-12-12", -350, "Kiosk").await,
        alex.paid("2026-12-11", -350, "Kiosk").await,
    ];
    let books = alex.paid("2026-12-13", -2_000, "Bookshop").await;
    let salary = alex.paid("2026-12-01", 200_000, "Northwind").await;
    let questions = alex.questions().await;
    let sizes: Vec<usize> = questions
        .iter()
        .map(|question| question["transactions"].as_array().unwrap().len())
        .collect();
    assert_eq!(sizes, [2, 1, 1]);
    assert_eq!(questions[0]["transactions"][0]["id"], kiosk[0].as_str());
    assert_eq!(questions[0]["rules"][0]["payee"], "Kiosk");
    assert_eq!(questions[2]["kind"], "income");

    let answer = "/api/transactions/category";
    let done = alex
        .post(
            answer,
            json!({ "transaction_ids": kiosk, "category": "leisure", "rule": payee("Kiosk") }),
        )
        .await;
    assert_eq!(done["others"], 0);
    assert_eq!(alex.questions().await.len(), 2);
    assert_eq!(alex.rules().await[0]["transactions"], 0);

    // All or nothing: an expense and an income take no category together.
    let mixed = json!({ "transaction_ids": [books, salary], "category": "leisure" });
    alex.refused(Method::POST, answer, mixed, "category_wrong_kind")
        .await;
    assert_eq!(alex.category(&books).await, Value::Null);
    let nobody = json!({ "transaction_ids": [], "category": "leisure" });
    alex.refused(Method::POST, answer, nobody, "bad_request")
        .await;

    alex.post("/api/transactions/category/undo", done).await;
    assert_eq!(alex.questions().await.len(), 3);
    assert!(alex.rules().await.is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_rule_goes_with_its_category(pool: PgPool) {
    let app = server(&pool);
    let alex = alex(&app, &pool).await;
    let club = alex.paid("2026-12-10", -900, "Club").await;
    let new = json!({ "name": "Hobbies", "kind": "expense", "parent": null, "mark": "half" });
    let made = alex.post("/api/categories", new).await;
    let hobbies = made["id"].as_str().unwrap();
    alex.rule(payee("Club"), hobbies).await;
    let path = format!("/api/categories/{hobbies}");
    alex.refused(Method::DELETE, &path, json!({}), "category_in_use")
        .await;

    // Archived, the rule still sets it.
    alex.does(Method::POST, &format!("{path}/archive"), None)
        .await;
    assert_eq!(alex.category(&club).await, hobbies);
    let listed = alex.get(&format!("/api/categories?{TODAY}")).await;
    let mut listed = listed.as_array().unwrap().iter();
    let archived = listed.find(|one| one["id"] == hobbies).unwrap();
    assert_eq!(archived["rules"], 1);

    let into = json!({ "into": "leisure" });
    let moved = alex.post(&format!("{path}/merge"), into).await;
    assert_eq!(moved["rules"], 1);
    assert_eq!(alex.category(&club).await, "leisure");
    assert_eq!(alex.rules().await[0]["category"], "leisure");

    // What is no expense anymore isn't the rule's.
    let flow = format!("/api/transactions/{club}/flow");
    alex.put(&flow, json!({ "flow": "ignored" })).await;
    assert_eq!(alex.rules().await[0]["transactions"], 0);
    alex.put(&flow, json!({ "flow": "expense" })).await;
    assert_eq!(alex.rules().await[0]["transactions"], 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn no_one_reaches_another_users_rules(pool: PgPool) {
    let app = server(&pool);
    let alex = alex(&app, &pool).await;
    let rui = rui(&alex).await;
    let ride = alex.paid("2026-12-10", -900, "Bolt").await;
    let id = alex.rule(payee("Bolt"), "transport").await;
    let theirs = rui.paid("2026-12-10", -900, "Bolt").await;
    rui.synced().await;

    assert_eq!(rui.category(&theirs).await, Value::Null);
    assert!(rui.rules().await.is_empty());
    let not_found = "not_found";
    let path = format!("/api/category-rules/{id}");
    let rule = json!({ "when": payee("Bolt"), "category": "rent" });
    rui.refused(Method::PUT, &path, json!({ "rule": rule }), not_found)
        .await;
    rui.refused(Method::DELETE, &path, json!({}), not_found)
        .await;
    let order = json!({ "ids": [id] });
    rui.refused(
        Method::PUT,
        "/api/category-rules/order",
        order,
        "rules_changed",
    )
    .await;
    let both = json!({ "transaction_ids": [theirs, ride], "category": "rent" });
    rui.refused(Method::POST, "/api/transactions/category", both, not_found)
        .await;
    let offers = format!("/api/transactions/{ride}/category-rules");
    let (status, _) = rui.try_to(Method::GET, &offers, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // An undo that names another's things changes none of them.
    let undo = json!({
        "before": [{ "transaction_id": ride, "category": "rent" }],
        "rule": { "id": id, "was": null }, "others": 0,
    });
    rui.post("/api/transactions/category/undo", undo).await;
    assert_eq!(alex.rules().await.len(), 1);
    assert_eq!(alex.category(&ride).await, "transport");
    assert_eq!(rui.questions().await.len(), 1);
}
