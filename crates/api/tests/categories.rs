//! Categories, against Postgres (see `db.rs` for `DATABASE_URL`). The rules are
//! tested in `rahvo-domain`; here, what is stored, what the month and the list
//! make of it, and that no one sees another user's.

mod common;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use common::{assert_error, call};
use rahvo_api::{AppState, app};
use serde_json::{Value, json};
use sqlx::PgPool;

const TODAY: &str = "today=2026-12-18";

struct User<'a> {
    app: &'a Router,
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

    async fn add(&self, path: &str, body: Value) -> String {
        let made = self.does(Method::POST, path, Some(body)).await;
        made["id"].as_str().unwrap().to_owned()
    }

    async fn put(&self, path: &str, body: Value) {
        self.does(Method::PUT, path, Some(body)).await;
    }

    async fn post(&self, path: &str) {
        self.does(Method::POST, path, None).await;
    }

    async fn refused(&self, method: Method, path: &str, body: Value, code: &str) {
        let (status, answer) = self.try_to(method, path, Some(body)).await;
        assert!(status.is_client_error(), "{path}: {status} {answer}");
        assert_error(&answer, code);
    }

    async fn category(&self, name: &str, parent: Option<&str>) -> String {
        self.add(
            "/api/categories",
            json!({ "name": name, "kind": "expense", "parent": parent, "mark": "half" }),
        )
        .await
    }

    /// One category as the list has it.
    async fn the(&self, id: &str) -> Value {
        self.get(&format!("/api/categories?{TODAY}"))
            .await
            .as_array()
            .unwrap()
            .iter()
            .find(|category| category["id"] == id)
            .unwrap_or_else(|| panic!("no category {id}"))
            .clone()
    }

    async fn account(&self) -> String {
        self.add(
            "/api/accounts",
            json!({ "name": "Main", "kind": "checking", "currency": "EUR" }),
        )
        .await
    }

    async fn spend(&self, account: &str, on: &str, amount: i64, category: Option<&str>) -> String {
        self.add("/api/transactions", spent(account, on, amount, category))
            .await
    }

    async fn transaction(&self, id: &str) -> Value {
        self.listed("")
            .await
            .into_iter()
            .find(|tx| tx["id"] == id)
            .unwrap_or_else(|| panic!("no transaction {id}"))
    }

    async fn listed(&self, query: &str) -> Vec<Value> {
        let listed = self.get(&format!("/api/transactions?{query}")).await;
        listed.as_array().unwrap().clone()
    }

    async fn envelope(&self, name: &str, from: &str, categories: &[&str]) -> String {
        self.add("/api/plan-items", envelope(name, from, categories))
            .await
    }

    async fn month(&self, holding: &str) -> Value {
        self.get(&format!("/api/month?{TODAY}&period={holding}"))
            .await["month"]
            .clone()
    }

    /// What was spent from a plan item in the month holding that day.
    async fn used(&self, item: &str, holding: &str) -> i64 {
        let month = self.month(holding).await;
        let items = month["items"].as_array().unwrap();
        items.iter().find(|line| line["id"] == item).unwrap()["actual_minor"]
            .as_i64()
            .unwrap()
    }
}

fn spent(account: &str, on: &str, amount: i64, category: Option<&str>) -> Value {
    json!({
        "account_id": account, "booked_on": on, "amount_minor": amount, "description": "A shop",
        "counterparty_name": null, "plan_item_id": null, "flow": null, "category": category,
    })
}

fn envelope(name: &str, from: &str, categories: &[&str]) -> Value {
    json!({
        "type": "variable", "name": name, "amount_minor": 10_000, "due_day": null,
        "applies_from": from, "categories": categories,
    })
}

fn version(name: &str, from: &str, categories: &[&str]) -> Value {
    json!({
        "name": name, "amount_minor": 10_000, "due_day": null, "applies_from": from,
        "active": true, "categories": categories,
    })
}

fn server(pool: PgPool) -> Router {
    let state = AppState::new(pool);
    state.setup.set("K7QM-4TPA");
    app(state)
}

async fn alex(app: &Router) -> User<'_> {
    let setup = json!({
        "code": "k7qm 4tpa", "name": "Alex Doe", "email": "alex@example.com",
        "password": "a long admin passphrase",
    });
    let answer = call(app, Method::POST, "/api/setup", None, Some(setup)).await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    User {
        app,
        cookie: answer.session_cookie(),
    }
}

async fn rui<'a>(app: &'a Router, admin: &User<'_>) -> User<'a> {
    let password = "another long passphrase";
    admin
        .add(
            "/api/users",
            json!({ "name": "Rui", "email": "rui@example.com", "password": password }),
        )
        .await;
    let body = json!({ "email": "rui@example.com", "password": password });
    let answer = call(app, Method::POST, "/api/session", None, Some(body)).await;
    User {
        app,
        cookie: answer.session_cookie(),
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn everyone_starts_with_the_same_categories_in_their_language(pool: PgPool) {
    let app = server(pool);
    let alex = alex(&app).await;
    let english = alex.get("/api/categories").await;
    assert_eq!(english.as_array().unwrap().len(), 29);
    let rent = alex.the("rent").await;
    assert_eq!(
        rent,
        json!({
            "id": "rent", "built_in": true, "name": "Rent", "kind": "expense",
            "parent": "housing", "mark": "square", "hidden": false, "archived_at": null,
            "merged_into": null, "transactions": 0, "rules": 0, "in_use": true,
            "plan_item_id": null,
        })
    );
    let portuguese = alex.get("/api/categories?language=pt-BR").await;
    assert_eq!(portuguese[1]["name"], "Aluguel");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_built_in_category_can_only_be_hidden(pool: PgPool) {
    let app = server(pool);
    let alex = alex(&app).await;
    alex.post("/api/categories/housing/hide").await;
    assert_eq!(alex.the("rent").await["hidden"], true);
    // A child has no place without its parent.
    alex.post("/api/categories/rent/unhide").await;
    assert_eq!(alex.the("housing").await["hidden"], false);

    let built_in = "category_built_in";
    let path = "/api/categories/rent";
    alex.refused(Method::PATCH, path, json!({ "name": "Flat" }), built_in)
        .await;
    alex.refused(Method::DELETE, path, json!({}), built_in)
        .await;
    for action in ["archive", "unarchive"] {
        let path = format!("{path}/{action}");
        alex.refused(Method::POST, &path, json!({}), built_in).await;
    }
    let into = json!({ "into": "groceries" });
    alex.refused(Method::POST, "/api/categories/rent/merge", into, built_in)
        .await;
    let own = alex.category("Pets", None).await;
    let path = format!("/api/categories/{own}/hide");
    alex.refused(Method::POST, &path, json!({}), "not_found")
        .await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_category_is_added_renamed_moved_and_deleted(pool: PgPool) {
    let app = server(pool);
    let alex = alex(&app).await;
    let pets = alex.category("  Pets ", None).await;
    let vet = alex.category("Vet", Some(&pets)).await;
    let made = alex.the(&vet).await;
    assert_eq!(made["parent"], pets.as_str());
    assert_eq!(made["in_use"], false);
    assert_eq!(alex.the(&pets).await["name"], "Pets");

    let new = |name: &str, parent: Option<&str>| json!({ "name": name, "kind": "expense", "parent": parent, "mark": "half" });
    for (body, code) in [
        (new("pets", None), "category_name_taken"),
        (new("Groceries", None), "category_name_taken"),
        (new("VET", Some(&pets)), "category_name_taken"),
        (new(" ", None), "name_missing"),
        (new("Dog", Some(&vet)), "category_parent_invalid"),
        (new("Dog", Some("salary")), "category_parent_invalid"),
        (new("Dog", Some("nothing")), "category_parent_invalid"),
    ] {
        alex.refused(Method::POST, "/api/categories", body, code)
            .await;
    }
    // Only a built-in name in the language the user reads is in the way.
    let mercado = new("Mercado", None);
    let path = "/api/categories?language=pt-BR";
    alex.refused(Method::POST, path, mercado.clone(), "category_name_taken")
        .await;
    alex.add("/api/categories", mercado).await;

    let path = format!("/api/categories/{vet}");
    let change = json!({ "name": "Animal doctor", "parent": "health" });
    alex.does(Method::PATCH, &path, Some(change)).await;
    let moved = alex.the(&vet).await;
    assert_eq!(moved["name"], "Animal doctor");
    assert_eq!(moved["parent"], "health");
    assert_eq!(moved["mark"], "circle");
    // What is left out stays; null is the top level.
    alex.does(Method::PATCH, &path, Some(json!({ "mark": "bar" })))
        .await;
    assert_eq!(alex.the(&vet).await["parent"], "health");
    alex.does(Method::PATCH, &path, Some(json!({ "parent": null })))
        .await;
    let top = alex.the(&vet).await;
    assert_eq!(
        (&top["parent"], &top["mark"]),
        (&Value::Null, &json!("bar"))
    );

    alex.does(Method::PATCH, &path, Some(json!({ "parent": pets })))
        .await;
    let parent = format!("/api/categories/{pets}");
    let inside = json!({ "parent": "health" });
    alex.refused(Method::PATCH, &parent, inside, "category_has_children")
        .await;
    alex.refused(Method::DELETE, &parent, json!({}), "category_in_use")
        .await;
    alex.does(Method::DELETE, &path, None).await;
    alex.does(Method::DELETE, &parent, None).await;
    alex.refused(Method::DELETE, &parent, json!({}), "not_found")
        .await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_transaction_has_a_category_while_it_can_have_one(pool: PgPool) {
    let app = server(pool);
    let alex = alex(&app).await;
    let main = alex.account().await;
    let shop = alex.spend(&main, "2026-12-10", -1_000, None).await;
    let path = format!("/api/transactions/{shop}/category");
    assert_eq!(alex.transaction(&shop).await["category"], Value::Null);
    alex.put(&path, json!({ "category": "rent" })).await;
    let given = alex.transaction(&shop).await;
    assert_eq!(given["category"], "rent");
    assert_eq!(given["idle_category"], Value::Null);
    assert_eq!(alex.the("rent").await["transactions"], 1);

    let wrong = json!({ "category": "salary" });
    alex.refused(Method::PUT, &path, wrong, "category_wrong_kind")
        .await;
    let nobody = json!({ "category": "00000000-0000-4000-8000-0000000000ff" });
    alex.refused(Method::PUT, &path, nobody, "not_found").await;

    // Something else for a while: kept, not counted, and back afterwards.
    let flow = format!("/api/transactions/{shop}/flow");
    for other in ["transfer", "ignored", "income"] {
        alex.put(&flow, json!({ "flow": other })).await;
        let idle = alex.transaction(&shop).await;
        assert_eq!(idle["category"], Value::Null, "{other}");
        assert_eq!(idle["idle_category"], "rent", "{other}");
    }
    alex.put(&flow, json!({ "flow": "transfer" })).await;
    let on_transfer = json!({ "category": "rent" });
    alex.refused(Method::PUT, &path, on_transfer, "category_wrong_kind")
        .await;
    alex.put(&flow, json!({ "flow": "expense" })).await;
    assert_eq!(alex.transaction(&shop).await["category"], "rent");

    alex.put(&path, json!({ "category": null })).await;
    assert_eq!(alex.transaction(&shop).await["category"], Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_edited_or_restored_transaction_keeps_its_category(pool: PgPool) {
    let app = server(pool);
    let alex = alex(&app).await;
    let main = alex.account().await;
    let shop = alex.spend(&main, "2026-12-10", -1_000, Some("rent")).await;
    let edit = async |id: &str, mut body: Value, category: Option<Value>| {
        match category {
            Some(category) => body["category"] = category,
            None => _ = body.as_object_mut().unwrap().remove("category"),
        }
        let path = format!("/api/transactions/{id}");
        let edited = alex.does(Method::PUT, &path, Some(body)).await;
        (
            edited["id"].as_str().unwrap().to_owned(),
            edited["category"].clone(),
        )
    };
    let dearer = spent(&main, "2026-12-10", -2_000, None);
    let (shop, category) = edit(&shop, dearer.clone(), None).await;
    assert_eq!(category, "rent");
    let (shop, category) = edit(&shop, dearer.clone(), Some(json!("fuel"))).await;
    assert_eq!(category, "fuel");

    let path = format!("/api/transactions/{shop}");
    alex.does(Method::DELETE, &path, None).await;
    let back = alex
        .does(Method::POST, &format!("{path}/restore"), None)
        .await;
    assert_eq!(back["category"], "fuel");
    let shop = back["id"].as_str().unwrap();
    let history = alex.get(&format!("/api/transactions/{shop}/history")).await;
    assert_eq!(history[0]["transaction"]["category"], "rent");

    let (_, category) = edit(shop, dearer, Some(Value::Null)).await;
    assert_eq!(category, Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_list_is_filtered_by_category(pool: PgPool) {
    let app = server(pool);
    let alex = alex(&app).await;
    let main = alex.account().await;
    let gym = alex.category("Gym", Some("health")).await;
    alex.spend(&main, "2026-12-01", -100, Some("health")).await;
    alex.spend(&main, "2026-12-02", -200, Some(&gym)).await;
    alex.spend(&main, "2026-12-03", -300, None).await;
    alex.spend(&main, "2026-12-04", 400, None).await;
    let moved = alex.spend(&main, "2026-12-05", -500, None).await;
    alex.put(
        &format!("/api/transactions/{moved}/flow"),
        json!({ "flow": "transfer" }),
    )
    .await;
    let amounts = async |query: &str| -> Vec<i64> {
        let listed = alex.listed(query).await;
        listed
            .iter()
            .map(|tx| tx["amount_minor"].as_i64().unwrap())
            .collect()
    };
    assert_eq!(amounts("category=health").await, [-200, -100]);
    assert_eq!(amounts(&format!("category={gym}")).await, [-200]);
    assert_eq!(amounts("category=none").await, [400, -300]);
    assert_eq!(
        amounts("category=health&from=2026-12-02").await,
        [-200],
        "with the days"
    );
    alex.refused(
        Method::GET,
        "/api/transactions?category=nothing",
        json!(null),
        "not_found",
    )
    .await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_plan_item_takes_what_its_categories_cover(pool: PgPool) {
    let app = server(pool);
    let alex = alex(&app).await;
    let main = alex.account().await;
    let car = alex.envelope("Car", "2026-11-01", &["transport"]).await;
    let food = alex.envelope("Food", "2026-11-01", &["groceries"]).await;
    alex.spend(&main, "2026-11-10", -500, Some("fuel")).await;
    let fuel = alex.spend(&main, "2026-12-10", -700, Some("fuel")).await;
    assert_eq!(alex.used(&car, "2026-11-15").await, 500);
    assert_eq!(alex.used(&car, "2026-12-15").await, 700);
    let derived = alex.transaction(&fuel).await;
    assert_eq!(derived["plan_item_id"], Value::Null);
    assert_eq!(derived["category_item_id"], car.as_str());
    assert_eq!(alex.the("fuel").await["plan_item_id"], car.as_str());

    // A refund takes it off again.
    let refund = json!({
        "account_id": main, "booked_on": "2026-12-11", "amount_minor": 200, "description": "Back",
        "counterparty_name": null, "plan_item_id": null, "flow": "expense", "category": "fuel",
    });
    alex.add("/api/transactions", refund).await;
    assert_eq!(alex.used(&car, "2026-12-15").await, 500);
    let month = alex.month("2026-12-15").await;
    assert_eq!(
        month["categories"],
        json!([{ "category": "fuel", "total_minor": 500 }])
    );

    // The user's own link wins, also when it is to no item at all.
    let link = format!("/api/transactions/{fuel}/plan-item");
    alex.put(&link, json!({ "plan_item_id": food })).await;
    assert_eq!(alex.used(&food, "2026-12-15").await, 700);
    assert_eq!(alex.transaction(&fuel).await["category"], "fuel");
    let outside = json!({ "plan_item_id": null, "outside_plan": true });
    alex.put(&link, outside).await;
    let outside = alex.transaction(&fuel).await;
    assert_eq!(outside["outside_plan"], true);
    assert_eq!(outside["category_item_id"], Value::Null);
    assert_eq!(
        alex.month("2026-12-15").await["cascade"]["unplanned_minor"],
        700
    );
    alex.put(&link, json!({ "plan_item_id": null })).await;
    assert_eq!(alex.used(&car, "2026-12-15").await, 500);

    // From December on it covers something else: November stays.
    let path = format!("/api/plan-items/{car}/versions");
    let body = version("Car", "2026-12-01", &["travel"]);
    alex.does(Method::POST, &path, Some(body)).await;
    assert_eq!(alex.used(&car, "2026-11-15").await, 500);
    assert_eq!(alex.used(&car, "2026-12-15").await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_category_counts_against_one_item_at_most(pool: PgPool) {
    let app = server(pool);
    let alex = alex(&app).await;
    let food = alex.envelope("Food", "2026-11-01", &["groceries"]).await;
    let car = alex.envelope("Car", "2026-11-01", &["transport"]).await;
    let conflict = "category_covered";
    let plan = "/api/plan-items";
    let second = envelope("Second", "2026-12-01", &["groceries"]);
    alex.refused(Method::POST, plan, second, conflict).await;
    let child = envelope("Second", "2026-12-01", &["fuel"]);
    alex.refused(Method::POST, plan, child, conflict).await;
    assert_eq!(alex.get(plan).await.as_array().unwrap().len(), 2);

    let path = format!("/api/plan-items/{food}/versions");
    let both = version("Food", "2026-12-01", &["groceries", "transport"]);
    alex.refused(Method::POST, &path, both.clone(), conflict)
        .await;
    let all = json!({ "versions": [both] });
    alex.refused(Method::PUT, &path, all, conflict).await;
    // Once the other lets go of it, it may.
    let free = version("Car", "2026-12-01", &[]);
    alex.does(
        Method::POST,
        &format!("/api/plan-items/{car}/versions"),
        Some(free),
    )
    .await;
    let taken = version("Food", "2026-12-01", &["groceries", "transport"]);
    alex.does(Method::POST, &path, Some(taken)).await;

    let wrong = envelope("Pay", "2026-12-01", &["salary"]);
    alex.refused(Method::POST, plan, wrong, "category_wrong_kind")
        .await;
    let mut saving = envelope("Jar", "2026-12-01", &["travel"]);
    saving["type"] = json!("saving");
    alex.refused(Method::POST, plan, saving, "category_wrong_kind")
        .await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_archived_category_keeps_what_it_has(pool: PgPool) {
    let app = server(pool);
    let alex = alex(&app).await;
    let main = alex.account().await;
    let pets = alex.category("Pets", None).await;
    let vet = alex.category("Vet", Some(&pets)).await;
    let toys = alex.category("Toys", Some(&pets)).await;
    let tx = alex.spend(&main, "2026-12-10", -900, Some(&vet)).await;
    let do_to = async |id: &str, action: &str| {
        alex.post(&format!("/api/categories/{id}/{action}")).await;
    };
    let archived = async |id: &str| !alex.the(id).await["archived_at"].is_null();
    do_to(&toys, "archive").await;
    do_to(&pets, "archive").await;
    assert!(archived(&vet).await);
    assert_eq!(alex.transaction(&tx).await["category"], vet.as_str());
    alex.refused(
        Method::DELETE,
        &format!("/api/categories/{vet}"),
        json!({}),
        "category_in_use",
    )
    .await;
    // It comes back as it was: Toys had been archived before.
    do_to(&pets, "unarchive").await;
    assert!(!archived(&pets).await && !archived(&vet).await && archived(&toys).await);
    do_to(&pets, "archive").await;
    do_to(&toys, "unarchive").await;
    assert!(!archived(&pets).await && archived(&vet).await && !archived(&toys).await);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_merge_moves_everything_and_can_be_undone(pool: PgPool) {
    let app = server(pool);
    let alex = alex(&app).await;
    let main = alex.account().await;
    let pets = alex.category("Pets", None).await;
    let vet = alex.category("Vet", Some(&pets)).await;
    let item = alex.envelope("Animals", "2026-11-01", &[&pets]).await;
    let food = alex.spend(&main, "2026-12-10", -900, Some(&pets)).await;
    let visit = alex.spend(&main, "2026-12-11", -100, Some(&vet)).await;
    assert_eq!(alex.used(&item, "2026-12-15").await, 1_000);

    let path = format!("/api/categories/{pets}/merge");
    for (body, code) in [
        (json!({ "into": "salary" }), "category_merge_invalid"),
        (json!({ "into": pets }), "category_merge_invalid"),
        (json!({ "into": "nothing" }), "not_found"),
        (
            json!({ "into": "rent", "children": "under_target" }),
            "category_merge_invalid",
        ),
    ] {
        alex.refused(Method::POST, &path, body, code).await;
    }
    let body = json!({ "into": "leisure", "children": "under_target" });
    let moved = alex.does(Method::POST, &path, Some(body)).await;
    assert_eq!(
        moved,
        json!({ "transactions": 1, "rules": 0, "plan_items": 1 })
    );
    assert_eq!(alex.transaction(&food).await["category"], "leisure");
    assert_eq!(alex.transaction(&visit).await["category"], vet.as_str());
    assert_eq!(alex.the(&vet).await["parent"], "leisure");
    let gone = alex.the(&pets).await;
    assert_eq!(gone["merged_into"], "leisure");
    assert_eq!(gone["transactions"], 0);
    assert!(gone["archived_at"].is_string());
    // The plan covers what it became.
    assert_eq!(alex.used(&item, "2026-12-15").await, 1_000);
    let plan = alex.get("/api/plan-items").await;
    assert_eq!(plan[0]["versions"][0]["categories"], json!(["leisure"]));

    alex.post(&format!("/api/categories/{pets}/unarchive"))
        .await;
    assert_eq!(alex.transaction(&food).await["category"], pets.as_str());
    assert_eq!(alex.the(&vet).await["parent"], pets.as_str());
    let plan = alex.get("/api/plan-items").await;
    assert_eq!(plan[0]["versions"][0]["categories"], json!([pets]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_category_is_tried_before_it_is_given(pool: PgPool) {
    let app = server(pool);
    let alex = alex(&app).await;
    let main = alex.account().await;
    alex.envelope("Food", "2026-12-01", &["groceries"]).await;
    let shop = alex.spend(&main, "2026-12-10", -900, None).await;
    let change = json!({ "change": "set_category", "id": shop, "category": "groceries" });
    let path = format!("/api/month/preview?{TODAY}");
    let tried = alex.does(Method::POST, &path, Some(change)).await;
    let unplanned = |side: &str| tried[side]["month"]["cascade"]["unplanned_minor"].clone();
    assert_eq!(
        (unplanned("before"), unplanned("after")),
        (json!(900), json!(0))
    );
    assert_eq!(alex.transaction(&shop).await["category"], Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn no_one_reaches_another_users_categories(pool: PgPool) {
    let app = server(pool);
    let alex = alex(&app).await;
    let rui = rui(&app, &alex).await;
    let pets = alex.category("Pets", None).await;
    let main = alex.account().await;
    let shop = alex.spend(&main, "2026-12-10", -900, Some(&pets)).await;
    alex.post("/api/categories/health/hide").await;

    assert_eq!(
        rui.get("/api/categories").await.as_array().unwrap().len(),
        29
    );
    assert_eq!(rui.the("health").await["hidden"], false);
    let theirs = rui.account().await;
    let own = rui.category("Pets", None).await;
    let not_found = "not_found";
    let path = format!("/api/categories/{pets}");
    rui.refused(Method::PATCH, &path, json!({ "name": "Mine" }), not_found)
        .await;
    rui.refused(Method::DELETE, &path, json!({}), not_found)
        .await;
    for action in ["archive", "unarchive"] {
        let path = format!("{path}/{action}");
        rui.refused(Method::POST, &path, json!({}), not_found).await;
    }
    let merge = format!("/api/categories/{own}/merge");
    rui.refused(Method::POST, &merge, json!({ "into": pets }), not_found)
        .await;
    rui.refused(
        Method::PUT,
        &format!("/api/transactions/{shop}/category"),
        json!({ "category": "rent" }),
        not_found,
    )
    .await;
    let body = spent(&theirs, "2026-12-10", -900, Some(&pets));
    rui.refused(Method::POST, "/api/transactions", body, not_found)
        .await;
    let body = envelope("Animals", "2026-12-01", &[&pets]);
    rui.refused(Method::POST, "/api/plan-items", body, not_found)
        .await;
    let body = json!({ "name": "Dog", "kind": "expense", "parent": pets, "mark": "half" });
    rui.refused(
        Method::POST,
        "/api/categories",
        body,
        "category_parent_invalid",
    )
    .await;
    rui.refused(
        Method::GET,
        &format!("/api/transactions?category={pets}"),
        json!(null),
        not_found,
    )
    .await;
    assert_eq!(alex.the(&pets).await["name"], "Pets");
}
