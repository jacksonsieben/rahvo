//! The plan (spec 01, "Plan item").
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/plan-items` | every item with its versions |
//! | `POST /api/plan-items` | adds one |
//! | `POST /api/plan-items/{id}/versions` | changes one from a period on |
//! | `PUT /api/plan-items/{id}/versions` | puts these versions in place of the ones it has |
//! | `DELETE /api/plan-items/{id}` | takes back one no transaction is linked to |
//! | `PUT /api/plan-items/{id}/skips/{day}` | "skip it this month", for the period holding that day |
//! | `DELETE /api/plan-items/{id}/skips/{day}` | expects it again |

use api_types::month as api;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{delete, get, post, put},
};
use chrono::NaiveDate;
use rahvo_domain::{
    month::{
        period::Period,
        plan::{PlanItem, PlanItemType, PlanVersion},
    },
    record,
};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    json::{JsonBody, PathParam, QueryParams},
    month::{self, Today, load::unexpected},
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/plan-items", get(list).post(add))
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
}

/// The user's plan, in the order it was written.
pub(crate) async fn load(db: &mut PgConnection, user_id: Uuid) -> Result<Vec<PlanItem>, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT i.id, i.type, v.applies_from, v.name, v.amount_minor, v.due_day, v.active
         FROM plan_items i
         JOIN plan_item_versions v ON v.plan_item_id = i.id AND v.user_id = i.user_id
         WHERE i.user_id = $1
         ORDER BY i.created_at, i.id, v.applies_from",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;

    let mut plan: Vec<PlanItem> = Vec::new();
    for row in rows {
        let version = PlanVersion {
            applies_from: row.applies_from,
            name: row.name,
            amount_minor: row.amount_minor,
            due_day: row.due_day.and_then(|day| u32::try_from(day).ok()),
            active: row.active,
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

fn to_api(item: PlanItem) -> api::PlanItem {
    api::PlanItem {
        id: item.id,
        kind: kind_to_api(item.kind),
        versions: item
            .versions
            .into_iter()
            .map(|version| api::PlanItemVersion {
                applies_from: version.applies_from,
                name: version.name,
                amount_minor: version.amount_minor,
                due_day: version.due_day,
                active: version.active,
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
    Ok(Json(plan.into_iter().map(to_api).collect()))
}

async fn add(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<api::NewPlanItem>,
) -> Result<(StatusCode, Json<api::PlanItem>), ApiError> {
    let mut tx = state.pool.begin().await?;
    let item = write(&mut tx, user.id, body).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(to_api(item))))
}

/// Adds an item with its first version.
pub(crate) async fn write(
    db: &mut PgConnection,
    user_id: Uuid,
    new: api::NewPlanItem,
) -> Result<PlanItem, ApiError> {
    let kind = kind_from_api(new.kind);
    let version = checked(api::PlanItemVersion {
        applies_from: new.applies_from,
        name: new.name,
        amount_minor: new.amount_minor,
        due_day: new.due_day,
        active: true,
    })?;
    let id: Uuid =
        sqlx::query_scalar("INSERT INTO plan_items (user_id, type) VALUES ($1, $2) RETURNING id")
            .bind(user_id)
            .bind(kind.as_str())
            .fetch_one(&mut *db)
            .await?;
    save_version(db, user_id, id, &version).await?;
    Ok(PlanItem {
        id,
        kind,
        versions: vec![version],
    })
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
    JsonBody(body): JsonBody<api::PlanItemVersions>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    set_versions(&mut tx, user.id, id, body.versions).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Makes `versions` the only ones the item has.
pub(crate) async fn set_versions(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    versions: Vec<api::PlanItemVersion>,
) -> Result<(), ApiError> {
    if versions.is_empty() {
        return Err(ApiError::bad_request("A plan item needs a version"));
    }
    must_exist(db, user_id, id).await?;
    sqlx::query("DELETE FROM plan_item_versions WHERE plan_item_id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(&mut *db)
        .await?;
    for version in versions {
        save_version(db, user_id, id, &checked(version)?).await?;
    }
    Ok(())
}

/// A version of a day that has one already takes its place.
async fn add_version(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::PlanItemVersion>,
) -> Result<StatusCode, ApiError> {
    let version = checked(body)?;
    let mut db = state.pool.acquire().await?;
    must_exist(&mut db, user.id, id).await?;
    save_version(&mut db, user.id, id, &version).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn checked(version: api::PlanItemVersion) -> Result<PlanVersion, record::Invalid> {
    Ok(PlanVersion {
        applies_from: record::date(version.applies_from)?,
        name: record::name(&version.name)?,
        amount_minor: record::planned(version.amount_minor)?,
        due_day: record::due_day(version.due_day)?,
        active: version.active,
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
             (plan_item_id, user_id, applies_from, name, amount_minor, due_day, active)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (plan_item_id, applies_from) DO UPDATE
         SET name = excluded.name, amount_minor = excluded.amount_minor,
             due_day = excluded.due_day, active = excluded.active",
    )
    .bind(item)
    .bind(user_id)
    .bind(version.applies_from)
    .bind(&version.name)
    .bind(version.amount_minor)
    .bind(version.due_day.and_then(|day| i32::try_from(day).ok()))
    .bind(version.active)
    .execute(connection)
    .await?;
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
    if exists {
        Ok(())
    } else {
        Err(ApiError::not_found("No such plan item"))
    }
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
