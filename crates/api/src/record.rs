//! Accounts and transactions (spec 01, "Record layer").
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/accounts` | the user's accounts |
//! | `POST /api/accounts` | adds one kept by hand |
//! | `GET /api/transactions?from=&to=` | the newest 500 booked in those days |
//! | `POST /api/transactions` | writes one by hand |
//! | `DELETE /api/transactions/{id}` | voids one written by hand |
//! | `PUT /api/transactions/{id}/flow` | says what it is |
//! | `PUT /api/transactions/{id}/plan-item` | links it to a plan item, or to none |

use api_types::month as api;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{delete, get, put},
};
use chrono::NaiveDate;
use rahvo_domain::{
    flow::Flow,
    record::{self, AccountKind},
};
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    json::{JsonBody, PathParam, QueryParams},
    month::load::unexpected,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/accounts", get(accounts).post(add_account))
        .route("/api/transactions", get(transactions).post(add_transaction))
        .route("/api/transactions/{id}", delete(void))
        .route("/api/transactions/{id}/flow", put(set_flow))
        .route("/api/transactions/{id}/plan-item", put(set_plan_item))
}

async fn accounts(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<api::Account>>, ApiError> {
    let rows: Vec<(Uuid, String, String, String)> = sqlx::query_as(
        "SELECT id, name, kind, currency FROM accounts WHERE user_id = $1 ORDER BY created_at, id",
    )
    .bind(user.id)
    .fetch_all(&state.pool)
    .await?;
    let accounts = rows
        .into_iter()
        .map(|(id, name, kind, currency)| {
            Ok(api::Account {
                id,
                name,
                kind: match AccountKind::parse(&kind)
                    .ok_or_else(|| unexpected("account kind", &kind))?
                {
                    AccountKind::Checking => api::AccountKind::Checking,
                    AccountKind::Savings => api::AccountKind::Savings,
                    AccountKind::Investment => api::AccountKind::Investment,
                },
                currency,
            })
        })
        .collect::<Result<_, ApiError>>()?;
    Ok(Json(accounts))
}

async fn add_account(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<api::NewAccount>,
) -> Result<(StatusCode, Json<api::Account>), ApiError> {
    let name = record::name(&body.name)?;
    let currency = record::currency(&body.currency)?;
    let kind = match body.kind {
        api::AccountKind::Checking => AccountKind::Checking,
        api::AccountKind::Savings => AccountKind::Savings,
        api::AccountKind::Investment => AccountKind::Investment,
    };
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO accounts (user_id, name, kind, currency) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(user.id)
    .bind(&name)
    .bind(kind.as_str())
    .bind(&currency)
    .fetch_one(&state.pool)
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(api::Account {
            id,
            name,
            kind: body.kind,
            currency,
        }),
    ))
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    account_id: Uuid,
    source: String,
    booked_on: NaiveDate,
    amount_minor: i64,
    currency: String,
    description: String,
    counterparty_name: Option<String>,
    flow: Option<String>,
    plan_item_id: Option<Uuid>,
}

impl TryFrom<Row> for api::Transaction {
    type Error = ApiError;

    fn try_from(row: Row) -> Result<Self, ApiError> {
        let flow = match row.flow {
            Some(flow) => Flow::parse(&flow).ok_or_else(|| unexpected("flow", &flow))?,
            None => Flow::by_default(row.amount_minor),
        };
        Ok(Self {
            id: row.id,
            account_id: row.account_id,
            manual: row.source == "manual",
            booked_on: row.booked_on,
            amount_minor: row.amount_minor,
            currency: row.currency,
            description: row.description,
            counterparty_name: row.counterparty_name,
            flow: match flow {
                Flow::Income => api::Flow::Income,
                Flow::Expense => api::Flow::Expense,
                Flow::Transfer => api::Flow::Transfer,
                Flow::Saving => api::Flow::Saving,
                Flow::Ignored => api::Flow::Ignored,
            },
            plan_item_id: row.plan_item_id,
        })
    }
}

/// The user's transactions that were not voided, newest first: one by its id,
/// or the ones booked between two days.
async fn find(
    pool: &PgPool,
    user_id: Uuid,
    id: Option<Uuid>,
    days: &Days,
) -> Result<Vec<api::Transaction>, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT t.id, t.account_id, t.source, t.booked_on, t.amount_minor, t.currency,
                t.description, t.counterparty_name, f.flow, l.plan_item_id
         FROM transactions t
         LEFT JOIN transaction_flows f
             ON f.transaction_id = t.id AND f.user_id = t.user_id AND f.source <> 'suggestion'
         LEFT JOIN transaction_plan_items l
             ON l.transaction_id = t.id AND l.user_id = t.user_id AND l.source <> 'suggestion'
         WHERE t.user_id = $1
           AND t.voided_at IS NULL
           AND ($2::uuid IS NULL OR t.id = $2)
           AND ($3::date IS NULL OR t.booked_on >= $3)
           AND ($4::date IS NULL OR t.booked_on <= $4)
         ORDER BY t.booked_on DESC, t.id
         LIMIT 500",
    )
    .bind(user_id)
    .bind(id)
    .bind(days.from)
    .bind(days.to)
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(TryInto::try_into).collect()
}

#[derive(Default, Deserialize)]
struct Days {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
}

async fn transactions(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(days): QueryParams<Days>,
) -> Result<Json<Vec<api::Transaction>>, ApiError> {
    for day in [days.from, days.to].into_iter().flatten() {
        record::date(day)?;
    }
    Ok(Json(find(&state.pool, user.id, None, &days).await?))
}

async fn add_transaction(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<api::NewTransaction>,
) -> Result<(StatusCode, Json<api::Transaction>), ApiError> {
    let booked_on = record::date(body.booked_on)?;
    let amount_minor = record::moved(body.amount_minor)?;
    let description = record::optional_text(Some(&body.description))?.unwrap_or_default();
    let counterparty = record::optional_text(body.counterparty_name.as_deref())?;

    let mut tx = state.pool.begin().await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO transactions
             (user_id, account_id, currency, source, booked_on, amount_minor, description,
              counterparty_name)
         SELECT user_id, id, currency, 'manual', $3, $4, $5, $6
         FROM accounts WHERE id = $1 AND user_id = $2
         RETURNING id",
    )
    .bind(body.account_id)
    .bind(user.id)
    .bind(booked_on)
    .bind(amount_minor)
    .bind(description)
    .bind(counterparty)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("No such account"))?;
    if let Some(item) = body.plan_item_id {
        link(&mut tx, user.id, id, item).await?;
    }
    tx.commit().await?;

    let transaction = find(&state.pool, user.id, Some(id), &Days::default())
        .await?
        .pop()
        .ok_or_else(ApiError::internal)?;
    Ok((StatusCode::CREATED, Json(transaction)))
}

/// The record is insert-only: one written by hand is marked void, and the
/// database refuses any other change.
async fn void(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    let voided = sqlx::query(
        "UPDATE transactions SET voided_at = now()
         WHERE id = $1 AND user_id = $2 AND source = 'manual' AND voided_at IS NULL",
    )
    .bind(id)
    .bind(user.id)
    .execute(&state.pool)
    .await?
    .rows_affected();
    if voided == 1 {
        return Ok(StatusCode::NO_CONTENT);
    }
    let imported = find(&state.pool, user.id, Some(id), &Days::default()).await?;
    Err(if imported.is_empty() {
        no_transaction()
    } else {
        ApiError::conflict(
            "transaction_imported",
            "The bank reported this transaction, so it can't be removed: ignore it instead",
        )
    })
}

async fn set_flow(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::FlowRequest>,
) -> Result<StatusCode, ApiError> {
    let flow = match body.flow {
        api::Flow::Income => Flow::Income,
        api::Flow::Expense => Flow::Expense,
        api::Flow::Transfer => Flow::Transfer,
        api::Flow::Ignored => Flow::Ignored,
        api::Flow::Saving => {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                "flow_derived",
                "Saving is worked out from where the money went: link it to a saving item instead",
            ));
        }
    };
    let set = sqlx::query(
        "INSERT INTO transaction_flows (transaction_id, user_id, flow, source)
         SELECT id, user_id, $3, 'user' FROM transactions
         WHERE id = $1 AND user_id = $2 AND voided_at IS NULL
         ON CONFLICT (transaction_id) DO UPDATE SET flow = excluded.flow, source = 'user'",
    )
    .bind(id)
    .bind(user.id)
    .bind(flow.as_str())
    .execute(&state.pool)
    .await?
    .rows_affected();
    if set == 0 {
        return Err(no_transaction());
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn set_plan_item(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::PlanItemLinkRequest>,
) -> Result<StatusCode, ApiError> {
    if find(&state.pool, user.id, Some(id), &Days::default())
        .await?
        .is_empty()
    {
        return Err(no_transaction());
    }
    let mut connection = state.pool.acquire().await?;
    match body.plan_item_id {
        Some(item) => link(&mut connection, user.id, id, item).await?,
        None => {
            sqlx::query(
                "DELETE FROM transaction_plan_items WHERE transaction_id = $1 AND user_id = $2",
            )
            .bind(id)
            .bind(user.id)
            .execute(&mut *connection)
            .await?;
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn link(
    connection: &mut sqlx::PgConnection,
    user_id: Uuid,
    transaction: Uuid,
    item: Uuid,
) -> Result<(), ApiError> {
    let linked = sqlx::query(
        "INSERT INTO transaction_plan_items (transaction_id, user_id, plan_item_id, source)
         SELECT $1, user_id, id, 'user' FROM plan_items WHERE id = $3 AND user_id = $2
         ON CONFLICT (transaction_id) DO UPDATE
         SET plan_item_id = excluded.plan_item_id, source = 'user'",
    )
    .bind(transaction)
    .bind(user_id)
    .bind(item)
    .execute(connection)
    .await?
    .rows_affected();
    if linked == 0 {
        return Err(ApiError::not_found("No such plan item"));
    }
    Ok(())
}

fn no_transaction() -> ApiError {
    ApiError::not_found("No such transaction")
}
