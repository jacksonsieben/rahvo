//! The month (docs/spec/04-month.md). The rules are in `rahvo_domain::month`;
//! this reads what they need, and stores what the user decides.
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/month?period=` | the open month, or the one holding that day |
//! | `POST /api/month/preview` | the open month without a change and with it; nothing is saved |
//! | `PUT /api/main-income` | "yes, it is my salary": months follow that payer, or that description on that account when the bank names none |
//! | `DELETE /api/main-income` | back to calendar months |
//! | `POST /api/main-income/declined` | "no": that payer is not suggested again |
//! | `PUT /api/period-starts/{day}` | a month starts on that day |
//! | `DELETE /api/period-starts/{day}` | back to the start Rahvo finds |
//! | `PUT /api/periods/{day}/carry` | how much of that closed month carries over |
//!
//! The ones that depend on today's date take it as `?today=YYYY-MM-DD`, the date
//! where the user is; without it, it is the server's (UTC).

pub(crate) mod load;
mod preview;
pub(crate) mod view;

use api_types::month as api;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post, put},
};
use chrono::{NaiveDate, Utc};
use rahvo_domain::{
    month::{
        Tx,
        period::Period,
        salary::{MainIncome, NotASalary},
    },
    record,
};
use serde::Deserialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    cards,
    json::{JsonBody, PathParam, QueryParams},
};
use load::{Loaded, load};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/month", get(month))
        .route("/api/month/preview", post(preview::preview))
        .route(
            "/api/main-income",
            put(confirm_income).delete(forget_income),
        )
        .route("/api/main-income/declined", post(decline_income))
        .route(
            "/api/period-starts/{day}",
            put(set_start).delete(clear_start),
        )
        .route("/api/periods/{day}/carry", put(set_carry))
}

#[derive(Deserialize)]
pub(crate) struct Today {
    today: Option<NaiveDate>,
}

impl Today {
    pub(crate) fn at(today: Option<NaiveDate>) -> Self {
        Self { today }
    }

    /// Today where the user is.
    pub(crate) fn day(&self) -> Result<NaiveDate, record::Invalid> {
        match self.today {
            Some(day) => record::date(day),
            None => Ok(Utc::now().date_naive()),
        }
    }
}

#[derive(Deserialize)]
struct MonthQuery {
    today: Option<NaiveDate>,
    period: Option<NaiveDate>,
}

async fn month(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<MonthQuery>,
) -> Result<Json<api::MonthView>, ApiError> {
    let today = Today::at(query.today).day()?;
    let mut db = state.pool.acquire().await?;
    let loaded = load(&mut db, user.id, today, None).await?;
    let cards = cards::signals(&mut db, user.id, today, &loaded.currency).await?;
    Ok(Json(view::view(&loaded, cards, query.period)?))
}

/// The period of `user_id` that holds `day`.
pub(crate) async fn period_holding(
    db: &mut PgConnection,
    user_id: Uuid,
    today: NaiveDate,
    day: NaiveDate,
) -> Result<Period, ApiError> {
    let loaded = load(db, user_id, today, None).await?;
    loaded
        .ledger
        .periods()
        .into_iter()
        .find(|period| period.contains(day))
        .ok_or_else(no_period)
}

pub(crate) fn no_period() -> ApiError {
    ApiError::not_found("No month holds that day")
}

/// The credit the user points at, in a ledger of its currency.
async fn pointed_at(
    db: &mut PgConnection,
    user_id: Uuid,
    today: NaiveDate,
    id: Uuid,
) -> Result<(Loaded, Tx), ApiError> {
    let no_transaction = || ApiError::not_found("No such transaction");
    let currency: String =
        sqlx::query_scalar("SELECT currency FROM transactions WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .fetch_optional(&mut *db)
            .await?
            .ok_or_else(no_transaction)?;
    let loaded = load(db, user_id, today, Some(currency)).await?;
    let tx = loaded
        .ledger
        .txs
        .iter()
        .find(|tx| tx.id == id)
        .cloned()
        .ok_or_else(no_transaction)?;
    Ok((loaded, tx))
}

fn not_a_salary(reason: NotASalary) -> ApiError {
    let (code, message) = match reason {
        NotASalary::NotIncome => ("not_income", "Only money that came in can be a salary"),
        NotASalary::NoPayer => (
            "no_payer",
            "This transaction doesn't say who paid nor what it is, so the next one can't be \
             recognised",
        ),
    };
    ApiError::new(StatusCode::BAD_REQUEST, code, message)
}

async fn confirm_income(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Today>,
    JsonBody(body): JsonBody<api::MainIncomeRequest>,
) -> Result<StatusCode, ApiError> {
    let today = query.day()?;
    let mut db = state.pool.begin().await?;
    let (loaded, tx) = pointed_at(&mut db, user.id, today, body.transaction_id).await?;
    let source = MainIncome::confirm(&tx, &loaded.ledger.txs).map_err(not_a_salary)?;

    sqlx::query("DELETE FROM income_sources WHERE user_id = $1 AND is_main")
        .bind(user.id)
        .execute(&mut *db)
        .await?;
    sqlx::query(
        "INSERT INTO income_sources
             (user_id, is_main, payer_name, payer_iban, payer_description, payer_account_id,
              currency, expected_minor, tolerance_pct, expected_day, window_days, confirmed_on)
         VALUES ($1, true, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(user.id)
    .bind(&source.payer.name)
    .bind(&source.payer.iban)
    .bind(&source.payer.description)
    .bind(source.payer.account)
    .bind(&loaded.currency)
    .bind(source.expected_minor)
    .bind(small(source.tolerance_pct)?)
    .bind(small(source.expected_day)?)
    .bind(small(source.window_days)?)
    .bind(source.confirmed_on)
    .execute(&mut *db)
    .await?;
    sqlx::query("DELETE FROM declined_payers WHERE user_id = $1 AND payer_key = $2")
        .bind(user.id)
        .bind(source.payer.key())
        .execute(&mut *db)
        .await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

fn small(value: u32) -> Result<i32, ApiError> {
    i32::try_from(value).map_err(|_| ApiError::internal())
}

async fn forget_income(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<StatusCode, ApiError> {
    sqlx::query("DELETE FROM income_sources WHERE user_id = $1 AND is_main")
        .bind(user.id)
        .execute(&state.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn decline_income(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Today>,
    JsonBody(body): JsonBody<api::MainIncomeRequest>,
) -> Result<StatusCode, ApiError> {
    let today = query.day()?;
    let mut db = state.pool.acquire().await?;
    let (_, tx) = pointed_at(&mut db, user.id, today, body.transaction_id).await?;
    let payer = tx
        .payer
        .key()
        .ok_or_else(|| not_a_salary(NotASalary::NoPayer))?;
    sqlx::query(
        "INSERT INTO declined_payers (user_id, payer_key) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(user.id)
    .bind(payer)
    .execute(&mut *db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn set_start(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(day): PathParam<NaiveDate>,
    QueryParams(query): QueryParams<Today>,
    JsonBody(body): JsonBody<api::PeriodStartRequest>,
) -> Result<StatusCode, ApiError> {
    let starts_on = record::date(day)?;
    if starts_on > query.day()? {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "date_in_future",
            "A month can't start on a day that hasn't come yet",
        ));
    }

    let mut db = state.pool.begin().await?;
    let mut replaces = body.replaces;
    if let Some(moved) = body.replaces {
        // Moving a start the user set before: it still stands for the same one
        // of the starts Rahvo finds.
        let before: Option<Option<NaiveDate>> = sqlx::query_scalar(
            "DELETE FROM period_starts WHERE user_id = $1 AND starts_on = $2 RETURNING replaces",
        )
        .bind(user.id)
        .bind(moved)
        .fetch_optional(&mut *db)
        .await?;
        replaces = before.flatten().or(Some(moved));
    }
    sqlx::query(
        "INSERT INTO period_starts (user_id, starts_on, replaces) VALUES ($1, $2, $3)
         ON CONFLICT (user_id, starts_on) DO UPDATE SET replaces = excluded.replaces",
    )
    .bind(user.id)
    .bind(starts_on)
    .bind(replaces)
    .execute(&mut *db)
    .await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn clear_start(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(day): PathParam<NaiveDate>,
) -> Result<StatusCode, ApiError> {
    let cleared = sqlx::query("DELETE FROM period_starts WHERE user_id = $1 AND starts_on = $2")
        .bind(user.id)
        .bind(day)
        .execute(&state.pool)
        .await?
        .rows_affected();
    if cleared == 0 {
        return Err(ApiError::not_found("No start was set on that day"));
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn set_carry(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(day): PathParam<NaiveDate>,
    QueryParams(query): QueryParams<Today>,
    JsonBody(carry): JsonBody<api::Carry>,
) -> Result<StatusCode, ApiError> {
    let (carry, part) = match carry {
        // The default, but stored: choosing it is what ends the question.
        api::Carry::All => ("all", None),
        api::Carry::Nothing => ("nothing", None),
        api::Carry::Part { amount_minor } => ("part", Some(record::planned(amount_minor)?)),
    };
    let mut db = state.pool.begin().await?;
    let period = period_holding(&mut db, user.id, query.day()?, day).await?;
    if !period.is_closed() {
        return Err(ApiError::conflict(
            "period_open",
            "This month is still open: there is no result to carry yet",
        ));
    }

    sqlx::query("DELETE FROM period_carries WHERE user_id = $1 AND day BETWEEN $2 AND $3")
        .bind(user.id)
        .bind(period.start)
        .bind(period.end)
        .execute(&mut *db)
        .await?;
    sqlx::query(
        "INSERT INTO period_carries (user_id, day, carry, part_minor) VALUES ($1, $2, $3, $4)",
    )
    .bind(user.id)
    .bind(period.anchor())
    .bind(carry)
    .bind(part)
    .execute(&mut *db)
    .await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
