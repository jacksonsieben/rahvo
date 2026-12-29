//! The plan (spec 01, "Plan item").
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/plan-items` | every item with its versions |
//! | `GET /api/plan-items/history` | the closed months from before the user had a plan |
//! | `POST /api/plan-items` | adds one |
//! | `POST /api/plan-items/{id}/versions` | changes one from a period on |
//! | `PUT /api/plan-items/{id}/versions` | puts these versions in place of the ones it has |
//! | `DELETE /api/plan-items/{id}` | takes back one no transaction is linked to |
//! | `PUT /api/plan-items/{id}/skips/{day}` | "skip it this month", for the period holding that day |
//! | `DELETE /api/plan-items/{id}/skips/{day}` | expects it again |
//!
//! Adding an item, and putting its versions, take a `history_from`: it also holds
//! in the months from before the user had a plan, from that day's on. These need
//! `?today=`, as the month does.

use api_types::month as api;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{delete, get, post, put},
};
use chrono::NaiveDate;
use rahvo_domain::{
    category::{Categories, CategoryId, CategoryKind},
    month::{
        period::Period,
        plan::{PlanItem, PlanItemType, PlanVersion},
    },
    record,
};
use sqlx::PgConnection;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    categories,
    json::{JsonBody, PathParam, QueryParams},
    month::{
        self, Today,
        load::{place, unexpected},
    },
    transfers,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/plan-items", get(list).post(add))
        .route("/api/plan-items/history", get(history))
        .route("/api/plan-items/{id}", delete(remove))
        .route(
            "/api/plan-items/{id}/versions",
            post(add_version).put(put_versions),
        )
        .route("/api/plan-items/{id}/skips/{day}", put(skip).delete(unskip))
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    r#type: String,
    applies_from: NaiveDate,
    name: String,
    amount_minor: i64,
    due_day: Option<i32>,
    active: bool,
    account_id: Option<Uuid>,
    before_plan: bool,
}

/// The user's plan, in the order it was written.
pub(crate) async fn load(db: &mut PgConnection, user_id: Uuid) -> Result<Vec<PlanItem>, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT i.id, i.type, v.applies_from, v.name, v.amount_minor, v.due_day, v.active,
                v.account_id, v.before_plan
         FROM plan_items i
         JOIN plan_item_versions v ON v.plan_item_id = i.id AND v.user_id = i.user_id
         WHERE i.user_id = $1
         ORDER BY i.created_at, i.id, v.applies_from",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let covered: Vec<(Uuid, NaiveDate, Option<Uuid>, Option<String>)> = sqlx::query_as(
        "SELECT plan_item_id, applies_from, category_id, category_key
         FROM plan_item_categories WHERE user_id = $1
         ORDER BY category_key, category_id",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let mut covers: HashMap<(Uuid, NaiveDate), Vec<CategoryId>> = HashMap::new();
    for (item, from, id, key) in covered {
        covers
            .entry((item, from))
            .or_default()
            .push(categories::id_of(id, key.as_deref())?);
    }

    let mut plan: Vec<PlanItem> = Vec::new();
    for row in rows {
        let version = PlanVersion {
            applies_from: row.applies_from,
            name: row.name,
            amount_minor: row.amount_minor,
            due_day: row.due_day.and_then(|day| u32::try_from(day).ok()),
            active: row.active,
            categories: covers
                .remove(&(row.id, row.applies_from))
                .unwrap_or_default(),
            account: row.account_id,
            before_plan: row.before_plan,
        };
        match plan.last_mut() {
            Some(item) if item.id == row.id => item.versions.push(version),
            _ => plan.push(PlanItem {
                id: row.id,
                kind: PlanItemType::parse(&row.r#type)
                    .ok_or_else(|| unexpected("plan item type", &row.r#type))?,
                versions: vec![version],
            }),
        }
    }
    Ok(plan)
}

pub(crate) fn kind_to_api(kind: PlanItemType) -> api::PlanItemType {
    match kind {
        PlanItemType::Fixed => api::PlanItemType::Fixed,
        PlanItemType::Saving => api::PlanItemType::Saving,
        PlanItemType::Variable => api::PlanItemType::Variable,
        PlanItemType::ExpectedIncome => api::PlanItemType::ExpectedIncome,
    }
}

fn kind_from_api(kind: api::PlanItemType) -> PlanItemType {
    match kind {
        api::PlanItemType::Fixed => PlanItemType::Fixed,
        api::PlanItemType::Saving => PlanItemType::Saving,
        api::PlanItemType::Variable => PlanItemType::Variable,
        api::PlanItemType::ExpectedIncome => PlanItemType::ExpectedIncome,
    }
}

fn to_api(plan: &[PlanItem], item: &PlanItem, categories: &Categories) -> api::PlanItem {
    api::PlanItem {
        id: item.id,
        kind: kind_to_api(item.kind),
        versions: item
            .versions
            .iter()
            .enumerate()
            .map(|(at, version)| api::PlanItemVersion {
                applies_from: version.applies_from,
                name: version.name.clone(),
                amount_minor: version.amount_minor,
                due_day: version.due_day,
                active: version.active,
                categories: categories
                    .covered_now(plan, item.id, at)
                    .iter()
                    .map(CategoryId::to_string)
                    .collect(),
                account_id: version.account,
                before_plan: version.before_plan,
            })
            .collect(),
    }
}

async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<api::PlanItem>>, ApiError> {
    let mut db = state.pool.acquire().await?;
    let plan = load(&mut db, user.id).await?;
    let categories = categories::load(&mut db, user.id).await?;
    Ok(Json(
        plan.iter()
            .map(|item| to_api(&plan, item, &categories))
            .collect(),
    ))
}

async fn history(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Today>,
) -> Result<Json<api::PlanHistory>, ApiError> {
    let mut db = state.pool.acquire().await?;
    let loaded = month::load::load(&mut db, user.id, query.day()?, None).await?;
    let months = loaded.ledger.before_plan();
    Ok(Json(api::PlanHistory {
        months: months
            .iter()
            .map(|period| api::PeriodRef {
                start: period.start,
                month: period.month,
            })
            .collect(),
    }))
}

async fn add(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Today>,
    JsonBody(body): JsonBody<api::NewPlanItem>,
) -> Result<(StatusCode, Json<api::PlanItem>), ApiError> {
    let mut tx = state.pool.begin().await?;
    let item = write(&mut tx, user.id, body, query.day()?).await?;
    let plan = load(&mut tx, user.id).await?;
    let categories = categories::load(&mut tx, user.id).await?;
    let item = plan
        .iter()
        .find(|other| other.id == item)
        .map(|item| to_api(&plan, item, &categories))
        .ok_or_else(ApiError::internal)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(item)))
}

/// Adds an item with its first version.
pub(crate) async fn write(
    db: &mut PgConnection,
    user_id: Uuid,
    new: api::NewPlanItem,
    today: NaiveDate,
) -> Result<Uuid, ApiError> {
    transfers::lock(db, user_id).await?;
    let kind = kind_from_api(new.kind);
    let categories = categories::load(db, user_id).await?;
    let version = api::PlanItemVersion {
        applies_from: new.applies_from,
        name: new.name,
        amount_minor: new.amount_minor,
        due_day: new.due_day,
        active: true,
        categories: new.categories,
        account_id: new.account_id,
        before_plan: false,
    };
    let accounts = savings_accounts(db, user_id).await?;
    let version = checked(version, kind, &categories, &accounts)?;
    let id: Uuid =
        sqlx::query_scalar("INSERT INTO plan_items (user_id, type) VALUES ($1, $2) RETURNING id")
            .bind(user_id)
            .bind(kind.as_str())
            .fetch_one(&mut *db)
            .await?;
    save_version(db, user_id, id, &version).await?;
    if let Some(from) = new.history_from {
        extend_back(db, user_id, id, today, from).await?;
    }
    covered_once(db, user_id, id, &categories, &HashSet::new()).await?;
    Ok(id)
}

/// Makes the item hold also in the months from before the user had a plan, from
/// the one holding `from`. Months that had a plan are never rewritten.
async fn extend_back(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    today: NaiveDate,
    from: NaiveDate,
) -> Result<(), ApiError> {
    let mut ledger = month::load::load(db, user_id, today, None).await?.ledger;
    let history = ledger.before_plan();
    let item = ledger
        .plan
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(no_item)?;
    if !item.extend_back(&history, from) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "not_before_plan",
            "Only an item still in the plan can be extended, and only to the closed months from \
             before your first plan",
        ));
    }
    replace_versions(db, user_id, id, &item.versions).await
}

async fn replace_versions(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    versions: &[PlanVersion],
) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM plan_item_versions WHERE plan_item_id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(&mut *db)
        .await?;
    for version in versions {
        save_version(db, user_id, id, version).await?;
    }
    Ok(())
}

/// Takes back an item that was just added. One with a transaction linked to it
/// is ended instead (a version that is not active), so past months keep it.
async fn remove(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut db = state.pool.acquire().await?;
    must_exist(&mut db, user.id, id).await?;
    let removed = sqlx::query(
        "DELETE FROM plan_items i WHERE i.id = $1 AND i.user_id = $2
           AND NOT EXISTS (SELECT 1 FROM transaction_plan_items l
                           WHERE l.plan_item_id = i.id AND l.user_id = i.user_id)",
    )
    .bind(id)
    .bind(user.id)
    .execute(&mut *db)
    .await?
    .rows_affected();
    if removed == 0 {
        return Err(ApiError::conflict(
            "plan_item_in_use",
            "Transactions are linked to this plan item: end it instead",
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn put_versions(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    QueryParams(query): QueryParams<Today>,
    JsonBody(body): JsonBody<api::PlanItemVersions>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    set_versions(&mut tx, user.id, id, body, query.day()?).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Makes the versions of `body` the only ones the item has.
pub(crate) async fn set_versions(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    body: api::PlanItemVersions,
    today: NaiveDate,
) -> Result<(), ApiError> {
    if body.versions.is_empty() {
        return Err(ApiError::bad_request("A plan item needs a version"));
    }
    transfers::lock(db, user_id).await?;
    let (kind, categories, twice) = covering(db, user_id, id).await?;
    let accounts = savings_accounts(db, user_id).await?;
    let versions = body
        .versions
        .into_iter()
        .map(|version| checked(version, kind, &categories, &accounts))
        .collect::<Result<Vec<_>, _>>()?;
    replace_versions(db, user_id, id, &versions).await?;
    if let Some(from) = body.history_from {
        extend_back(db, user_id, id, today, from).await?;
    }
    covered_once(db, user_id, id, &categories, &twice).await
}

/// What a new version of an item is checked against: its type, the user's
/// categories, and what is covered twice already.
async fn covering(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<(PlanItemType, Categories, HashSet<(CategoryId, Uuid)>), ApiError> {
    let plan = load(db, user_id).await?;
    let item = plan.iter().find(|item| item.id == id).ok_or_else(no_item)?;
    let categories = categories::load(db, user_id).await?;
    let twice = categories.covered_twice(&plan, id);
    Ok((item.kind, categories, twice))
}

/// A category counts against one item at most. What was covered twice `before`
/// (a category moved under a covered one) is no reason to refuse a change.
async fn covered_once(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    categories: &Categories,
    before: &HashSet<(CategoryId, Uuid)>,
) -> Result<(), ApiError> {
    let plan = load(db, user_id).await?;
    let twice = categories.covered_twice(&plan, id);
    let Some((_, other)) = twice.difference(before).next() else {
        return Ok(());
    };
    let name = plan
        .iter()
        .find(|item| item.id == *other)
        .and_then(|item| item.versions.last())
        .map(|version| version.name.as_str())
        .unwrap_or_default();
    Err(ApiError::conflict(
        "category_covered",
        format!("{name} already covers this category: a category counts against one item at most"),
    ))
}

/// A version of a day that has one already takes its place.
async fn add_version(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::PlanItemVersion>,
) -> Result<StatusCode, ApiError> {
    let mut db = state.pool.begin().await?;
    transfers::lock(&mut db, user.id).await?;
    let (kind, categories, twice) = covering(&mut db, user.id, id).await?;
    let accounts = savings_accounts(&mut db, user.id).await?;
    let version = checked(body, kind, &categories, &accounts)?;
    save_version(&mut db, user.id, id, &version).await?;
    covered_once(&mut db, user.id, id, &categories, &twice).await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The user's accounts, and whether money moved into each is saving.
async fn savings_accounts(
    db: &mut PgConnection,
    user_id: Uuid,
) -> Result<HashMap<Uuid, bool>, ApiError> {
    let rows: Vec<(Uuid, String, bool)> =
        sqlx::query_as("SELECT id, kind, tracked FROM accounts WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(db)
            .await?;
    rows.into_iter()
        .map(|(id, kind, tracked)| Ok((id, place(&kind, tracked)?.takes_savings())))
        .collect()
}

fn checked(
    version: api::PlanItemVersion,
    kind: PlanItemType,
    known: &Categories,
    accounts: &HashMap<Uuid, bool>,
) -> Result<PlanVersion, ApiError> {
    if let Some(account) = version.account_id {
        if kind != PlanItemType::Saving {
            return Err(ApiError::bad_request(
                "Only a saving item goes into an account",
            ));
        }
        match accounts.get(&account) {
            None => return Err(ApiError::not_found("No such account")),
            Some(false) => {
                return Err(ApiError::new(
                    StatusCode::BAD_REQUEST,
                    "account_not_savings",
                    "A saving goes into a savings account, or an investment account the month follows",
                ));
            }
            Some(true) => {}
        }
    }
    let mut covers = Vec::new();
    for category in &version.categories {
        let id = categories::known(known, category)?;
        if known.kind(id) != CategoryKind::covered_by(kind) {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                "category_wrong_kind",
                "This plan item can't cover a category of that kind",
            ));
        }
        if !covers.contains(&id) {
            covers.push(id);
        }
    }
    Ok(PlanVersion {
        applies_from: record::date(version.applies_from)?,
        name: record::name(&version.name)?,
        amount_minor: record::planned(version.amount_minor)?,
        due_day: record::due_day(version.due_day)?,
        active: version.active,
        categories: covers,
        account: version.account_id,
        before_plan: version.before_plan,
    })
}

async fn save_version(
    connection: &mut PgConnection,
    user_id: Uuid,
    item: Uuid,
    version: &PlanVersion,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO plan_item_versions
             (plan_item_id, user_id, applies_from, name, amount_minor, due_day, active,
              account_id, before_plan)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (plan_item_id, applies_from) DO UPDATE
         SET name = excluded.name, amount_minor = excluded.amount_minor,
             due_day = excluded.due_day, active = excluded.active,
             account_id = excluded.account_id, before_plan = excluded.before_plan",
    )
    .bind(item)
    .bind(user_id)
    .bind(version.applies_from)
    .bind(&version.name)
    .bind(version.amount_minor)
    .bind(version.due_day.and_then(|day| i32::try_from(day).ok()))
    .bind(version.active)
    .bind(version.account)
    .bind(version.before_plan)
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "DELETE FROM plan_item_categories
         WHERE plan_item_id = $1 AND user_id = $2 AND applies_from = $3",
    )
    .bind(item)
    .bind(user_id)
    .bind(version.applies_from)
    .execute(&mut *connection)
    .await?;
    for category in &version.categories {
        sqlx::query(
            "INSERT INTO plan_item_categories
                 (plan_item_id, user_id, applies_from, category_id, category_key)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(item)
        .bind(user_id)
        .bind(version.applies_from)
        .bind(category.own())
        .bind(category.key())
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

async fn must_exist(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM plan_items WHERE id = $1 AND user_id = $2)",
    )
    .bind(id)
    .bind(user_id)
    .fetch_one(db)
    .await?;
    if exists { Ok(()) } else { Err(no_item()) }
}

fn no_item() -> ApiError {
    ApiError::not_found("No such plan item")
}

async fn skip(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam((id, day)): PathParam<(Uuid, NaiveDate)>,
    QueryParams(query): QueryParams<Today>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    skip_in(&mut tx, user.id, id, query.day()?, day).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Skips an item for the period holding `day`: `PUT /api/plan-items/{id}/skips/{day}`
/// and its preview. Run it in a database transaction.
pub(crate) async fn skip_in(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    today: NaiveDate,
    day: NaiveDate,
) -> Result<(), ApiError> {
    must_exist(db, user_id, id).await?;
    let period = month::period_holding(db, user_id, today, day).await?;
    expect_again(db, user_id, id, &period).await?;
    sqlx::query("INSERT INTO plan_item_skips (plan_item_id, user_id, day) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(user_id)
        .bind(period.anchor())
        .execute(db)
        .await?;
    Ok(())
}

async fn unskip(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam((id, day)): PathParam<(Uuid, NaiveDate)>,
    QueryParams(query): QueryParams<Today>,
) -> Result<StatusCode, ApiError> {
    let mut db = state.pool.acquire().await?;
    unskip_in(&mut db, user.id, id, query.day()?, day).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Expects an item again in the period holding `day`:
/// `DELETE /api/plan-items/{id}/skips/{day}` and its preview.
pub(crate) async fn unskip_in(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    today: NaiveDate,
    day: NaiveDate,
) -> Result<(), ApiError> {
    must_exist(db, user_id, id).await?;
    let period = month::period_holding(db, user_id, today, day).await?;
    expect_again(db, user_id, id, &period).await
}

async fn expect_again(
    connection: &mut PgConnection,
    user_id: Uuid,
    item: Uuid,
    period: &Period,
) -> Result<(), ApiError> {
    sqlx::query(
        "DELETE FROM plan_item_skips
         WHERE user_id = $1 AND plan_item_id = $2 AND day BETWEEN $3 AND $4",
    )
    .bind(user_id)
    .bind(item)
    .bind(period.start)
    .bind(period.end)
    .execute(connection)
    .await?;
    Ok(())
}
