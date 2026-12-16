//! The plan (spec 01, "Plan item").
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/plan-items` | every item with its versions |
//! | `POST /api/plan-items` | adds one |
//! | `POST /api/plan-items/{id}/versions` | changes one from a period on |
//! | `PUT /api/plan-items/{id}/skips/{day}` | "skip it this month", for the period holding that day |
//! | `DELETE /api/plan-items/{id}/skips/{day}` | expects it again |

use api_types::month as api;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post, put},
};
use chrono::NaiveDate;
use rahvo_domain::{
    month::{
        period::Period,
        plan::{PlanItem, PlanItemType, PlanVersion},
    },
    record,
};
use sqlx::{PgConnection, PgPool};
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
        .route("/api/plan-items/{id}/versions", post(add_version))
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
pub(crate) async fn load(pool: &PgPool, user_id: Uuid) -> Result<Vec<PlanItem>, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT i.id, i.type, v.applies_from, v.name, v.amount_minor, v.due_day, v.active
         FROM plan_items i
         JOIN plan_item_versions v ON v.plan_item_id = i.id AND v.user_id = i.user_id
         WHERE i.user_id = $1
         ORDER BY i.created_at, i.id, v.applies_from",
    )
    .bind(user_id)
    .fetch_all(pool)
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
    let plan = load(&state.pool, user.id).await?;
    Ok(Json(plan.into_iter().map(to_api).collect()))
}

async fn add(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<api::NewPlanItem>,
) -> Result<(StatusCode, Json<api::PlanItem>), ApiError> {
    let kind = kind_from_api(body.kind);
    let version = checked(api::PlanItemVersion {
        applies_from: body.applies_from,
        name: body.name,
        amount_minor: body.amount_minor,
        due_day: body.due_day,
        active: true,
    })?;

    let mut tx = state.pool.begin().await?;
    let id: Uuid =
        sqlx::query_scalar("INSERT INTO plan_items (user_id, type) VALUES ($1, $2) RETURNING id")
            .bind(user.id)
            .bind(kind.as_str())
            .fetch_one(&mut *tx)
            .await?;
    save_version(&mut tx, user.id, id, &version).await?;
    tx.commit().await?;
    let item = PlanItem {
        id,
        kind,
        versions: vec![version],
    };
    Ok((StatusCode::CREATED, Json(to_api(item))))
}

/// A version of a day that has one already takes its place.
async fn add_version(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::PlanItemVersion>,
) -> Result<StatusCode, ApiError> {
    let version = checked(body)?;
    must_exist(&state.pool, user.id, id).await?;
    let mut connection = state.pool.acquire().await?;
    save_version(&mut connection, user.id, id, &version).await?;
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

async fn must_exist(pool: &PgPool, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM plan_items WHERE id = $1 AND user_id = $2)",
    )
    .bind(id)
    .bind(user_id)
    .fetch_one(pool)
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
    must_exist(&state.pool, user.id, id).await?;
    let period = month::period_holding(&state.pool, user.id, query.day()?, day).await?;
    let mut tx = state.pool.begin().await?;
    expect_again(&mut tx, user.id, id, &period).await?;
    sqlx::query("INSERT INTO plan_item_skips (plan_item_id, user_id, day) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(user.id)
        .bind(period.anchor())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn unskip(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam((id, day)): PathParam<(Uuid, NaiveDate)>,
    QueryParams(query): QueryParams<Today>,
) -> Result<StatusCode, ApiError> {
    must_exist(&state.pool, user.id, id).await?;
    let period = month::period_holding(&state.pool, user.id, query.day()?, day).await?;
    let mut connection = state.pool.acquire().await?;
    expect_again(&mut connection, user.id, id, &period).await?;
    Ok(StatusCode::NO_CONTENT)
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
