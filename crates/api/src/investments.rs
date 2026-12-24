//! What is inside an investment account (docs/spec/08-investments.md, "What the
//! app shows"): read-only, from what the syncs of [`crate::trading212`] stored.
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/investments/{account}` | what it is worth, its holdings, what was put in, and its last movements |
//! | `GET /api/investments/{account}/holdings/{ticker}` | the buys, sells and dividends of a holding |
//! | `GET /api/investments/{account}/dividends?year=` | the dividends and interest of a year, this one by default |

use std::collections::HashMap;

use api_types::investment as api;
use axum::{Json, Router, extract::State, routing::get};
use chrono::{DateTime, Datelike, Local, NaiveDate, Utc};
use rahvo_domain::{
    flow::{Flow, Place, takes_from_savings},
    investment::{Movement, Side, billionths, held_since, minor, symbol, weeks},
    record::AccountKind,
};
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    json::{PathParam, QueryParams},
    month::load::{flow_of, place, unexpected},
};

/// What Trading 212 calls the fee of changing currency.
const FX_FEE: &str = "CURRENCY_CONVERSION_FEE";
/// How `raw` calls the history a dividend came from.
const DIVIDENDS: &str = "dividends";

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/investments/{account}", get(account))
        .route("/api/investments/{account}/holdings/{ticker}", get(holding))
        .route("/api/investments/{account}/dividends", get(dividends))
}

/// An investment account that is synced.
#[derive(sqlx::FromRow)]
struct AccountRow {
    id: Uuid,
    currency: String,
    tracked: bool,
    history_start: Option<NaiveDate>,
}

async fn find(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<AccountRow, ApiError> {
    sqlx::query_as(
        "SELECT id, currency, tracked, history_start FROM accounts
         WHERE user_id = $1 AND id = $2 AND kind = 'investment' AND NOT by_hand",
    )
    .bind(user_id)
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::not_found("No such investment account"))
}

/* ------------------------------------------------------------ the account */

#[derive(sqlx::FromRow)]
struct WorthRow {
    read_at: DateTime<Utc>,
    total_minor: i64,
    cash_minor: Option<i64>,
    invested_minor: Option<i64>,
}

async fn account(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<Json<api::InvestmentAccount>, ApiError> {
    let mut db = state.pool.acquire().await?;
    let db = &mut *db;
    let account = find(db, user.id, id).await?;

    let read: Option<WorthRow> = sqlx::query_as(
        "SELECT t.created_at AS read_at, t.amount_minor AS total_minor,
                max(p.amount_minor) FILTER (WHERE p.balance_type = 'cash') AS cash_minor,
                max(p.amount_minor) FILTER (WHERE p.balance_type = 'investments')
                    AS invested_minor
         FROM (SELECT * FROM balance_snapshots
               WHERE user_id = $1 AND account_id = $2 AND balance_type = 'total'
               ORDER BY created_at DESC LIMIT 1) t
         JOIN balance_snapshots p
             ON p.user_id = t.user_id AND p.account_id = t.account_id
                AND p.created_at = t.created_at
         GROUP BY t.created_at, t.amount_minor",
    )
    .bind(user.id)
    .bind(id)
    .fetch_optional(&mut *db)
    .await?;
    let holdings = match &read {
        Some(read) => holdings(db, user.id, id, read.read_at).await?,
        None => Vec::new(),
    };

    // One row a day: what was put in, and what was taken out.
    let moved: Vec<(NaiveDate, i64, i64)> = sqlx::query_as(
        "SELECT booked_on,
                COALESCE(sum(amount_minor) FILTER (WHERE amount_minor > 0), 0)::bigint,
                COALESCE(sum(amount_minor) FILTER (WHERE amount_minor < 0), 0)::bigint
         FROM transactions
         WHERE user_id = $1 AND account_id = $2 AND voided_at IS NULL
           AND raw #>> '{item,type}' = ANY($3) AND raw ->> 'history' <> $4
         GROUP BY booked_on",
    )
    .bind(user.id)
    .bind(id)
    .bind(Movement::MOVED.map(Movement::as_str))
    .bind(DIVIDENDS)
    .fetch_all(&mut *db)
    .await?;
    let worth: Vec<(NaiveDate, i64)> = sqlx::query_as(
        "SELECT DISTINCT ON (reference_date) reference_date, amount_minor
         FROM balance_snapshots
         WHERE user_id = $1 AND account_id = $2 AND balance_type = 'total'
         ORDER BY reference_date, created_at DESC",
    )
    .bind(user.id)
    .bind(id)
    .fetch_all(&mut *db)
    .await?;
    let net: Vec<(NaiveDate, i64)> = moved.iter().map(|(on, i, o)| (*on, i + o)).collect();
    // The days of what is stored are the server's (spec 08).
    let over_time = weeks(&worth, &net, Local::now().date_naive());

    Ok(Json(api::InvestmentAccount {
        account_id: id,
        cash_check: cash_check(db, user.id, id).await?,
        put_in_minor: moved.iter().map(|(_, put_in, _)| put_in).sum(),
        taken_out_minor: -moved.iter().map(|(.., taken_out)| taken_out).sum::<i64>(),
        history_start: account.history_start,
        over_time: over_time
            .into_iter()
            .map(|week| api::WorthPoint {
                on: week.ends_on,
                worth_minor: week.worth_minor,
                put_in_minor: week.put_in_minor,
            })
            .collect(),
        movements: movements(db, user.id, &account, &Wanted::LastMonth).await?,
        worth: read.map(|read| api::Worth {
            read_at: read.read_at,
            total_minor: read.total_minor,
            cash_minor: read.cash_minor.unwrap_or(0),
            invested_minor: read.invested_minor.unwrap_or(0),
            cost_minor: holdings.iter().map(|holding| holding.cost_minor).sum(),
        }),
        holdings,
        currency: account.currency,
    }))
}

#[derive(sqlx::FromRow)]
struct HoldingRow {
    ticker: String,
    isin: Option<String>,
    name: String,
    quantity: String,
    price: String,
    instrument_currency: String,
    value_minor: i64,
    cost_minor: i64,
}

async fn holdings(
    db: &mut PgConnection,
    user_id: Uuid,
    account_id: Uuid,
    read_at: DateTime<Utc>,
) -> Result<Vec<api::Holding>, ApiError> {
    let rows: Vec<HoldingRow> = sqlx::query_as(
        "SELECT ticker, isin, name, quantity::text, price::text, instrument_currency,
                value_minor, cost_minor
         FROM position_snapshots
         WHERE user_id = $1 AND account_id = $2 AND fetched_at = $3
         ORDER BY value_minor DESC, ticker",
    )
    .bind(user_id)
    .bind(account_id)
    .bind(read_at)
    .fetch_all(&mut *db)
    .await?;
    let fills: Vec<(String, DateTime<Utc>, String, String)> = sqlx::query_as(
        "SELECT ticker, filled_at, side, quantity::text FROM investment_fills
         WHERE user_id = $1 AND account_id = $2 ORDER BY filled_at, id",
    )
    .bind(user_id)
    .bind(account_id)
    .fetch_all(&mut *db)
    .await?;
    let mut bought: HashMap<String, Vec<(NaiveDate, Side, i128)>> = HashMap::new();
    for (ticker, at, side, quantity) in fills {
        let side = side_of(&side)?;
        let quantity = billionths(&quantity).unwrap_or(0);
        bought.entry(ticker).or_default().push((
            at.with_timezone(&Local).date_naive(),
            side,
            quantity,
        ));
    }
    Ok(rows
        .into_iter()
        .map(|row| api::Holding {
            symbol: symbol(&row.ticker).to_owned(),
            held_since: bought.remove(&row.ticker).and_then(held_since),
            ticker: row.ticker,
            isin: row.isin,
            name: row.name,
            quantity: row.quantity,
            price: row.price,
            price_currency: row.instrument_currency,
            value_minor: row.value_minor,
            cost_minor: row.cost_minor,
        })
        .collect())
}

fn side_of(side: &str) -> Result<Side, ApiError> {
    [Side::Buy, Side::Sell]
        .into_iter()
        .find(|known| known.as_str() == side)
        .ok_or_else(|| unexpected("side", side))
}

fn api_side(side: Side) -> api::MovementKind {
    match side {
        Side::Buy => api::MovementKind::Buy,
        Side::Sell => api::MovementKind::Sell,
    }
}

/* ---------------------------------------------------------- the cash check */

#[derive(sqlx::FromRow)]
struct CheckRow {
    read_at: DateTime<Utc>,
    checked_at: DateTime<Utc>,
    amount_minor: i64,
    off_minor: i64,
}

#[derive(sqlx::FromRow)]
struct ChangeRow {
    at: DateTime<Utc>,
    history: String,
    kind: String,
    name: Option<String>,
    amount_minor: i64,
}

/// The last check of the cash. When it is off, with what it added up: the same
/// rows as `check_cash` in [`crate::trading212::sync`], which decides.
async fn cash_check(
    db: &mut PgConnection,
    user_id: Uuid,
    account_id: Uuid,
) -> Result<Option<api::CashCheck>, ApiError> {
    let checks: Vec<CheckRow> = sqlx::query_as(
        "(SELECT created_at AS read_at, checked_at, amount_minor, off_minor
          FROM balance_snapshots
          WHERE user_id = $1 AND account_id = $2 AND balance_type = 'cash'
            AND off_minor IS NOT NULL AND checked_at IS NOT NULL
          ORDER BY created_at DESC LIMIT 1)
         UNION ALL
         (SELECT created_at, checked_at, amount_minor, off_minor
          FROM balance_snapshots
          WHERE user_id = $1 AND account_id = $2 AND balance_type = 'cash'
            AND off_minor = 0 AND checked_at IS NOT NULL
          ORDER BY created_at DESC LIMIT 1)",
    )
    .bind(user_id)
    .bind(account_id)
    .fetch_all(&mut *db)
    .await?;
    let mut checks = checks.into_iter();
    let Some(last) = checks.next() else {
        return Ok(None);
    };
    let matched = checks.next().filter(|_| last.off_minor != 0);
    let since: Vec<ChangeRow> = match &matched {
        Some(matched) => {
            sqlx::query_as(
                "SELECT (raw ->> 'at')::timestamptz AS at, raw ->> 'history' AS history,
                        COALESCE(raw #>> '{item,type}', '') AS kind,
                        COALESCE(raw #>> '{item,instrument,name}', raw #>> '{item,ticker}')
                            AS name,
                        amount_minor
                 FROM transactions
                 WHERE user_id = $1 AND account_id = $2 AND source = 'import'
                   AND (raw ->> 'at')::timestamptz <= $3 AND created_at <= $4
                   AND ((raw ->> 'at')::timestamptz > $5 OR created_at > $6)
                 UNION ALL
                 SELECT filled_at, 'orders', side, COALESCE(name, ticker), net_value_minor
                 FROM investment_fills
                 WHERE user_id = $1 AND account_id = $2 AND kind = 'TRADE'
                   AND filled_at <= $3 AND created_at <= $4
                   AND (filled_at > $5 OR created_at > $6)
                 ORDER BY at",
            )
            .bind(user_id)
            .bind(account_id)
            .bind(last.read_at)
            .bind(last.checked_at)
            .bind(matched.read_at)
            .bind(matched.checked_at)
            .fetch_all(&mut *db)
            .await?
        }
        None => Vec::new(),
    };
    Ok(Some(api::CashCheck {
        checked_at: last.checked_at,
        reported_minor: last.amount_minor,
        off_minor: last.off_minor,
        matched: matched.map(|matched| api::MatchedCash {
            at: matched.read_at,
            cash_minor: matched.amount_minor,
        }),
        since: since
            .into_iter()
            .map(|row| {
                Ok(api::CashChange {
                    at: row.at,
                    kind: match row.history.as_str() {
                        "orders" => api_side(side_of(&row.kind)?),
                        history => kind_of(Some(history), Some(&row.kind)),
                    },
                    name: row.name,
                    amount_minor: row.amount_minor,
                })
            })
            .collect::<Result<_, ApiError>>()?,
    }))
}

/* ----------------------------------------------------------- the movements */

/// What a transaction of the account is, by the history it came from and what
/// Trading 212 calls it.
fn kind_of(history: Option<&str>, kind: Option<&str>) -> api::MovementKind {
    if history == Some(DIVIDENDS) {
        return api::MovementKind::Dividend;
    }
    match kind.and_then(Movement::parse) {
        Some(Movement::Deposit) => api::MovementKind::Deposit,
        Some(Movement::Withdrawal) => api::MovementKind::Withdrawal,
        Some(Movement::Transfer) => api::MovementKind::Transfer,
        Some(Movement::Fee) => api::MovementKind::Fee,
        Some(Movement::InterestOnCash) => api::MovementKind::Interest,
        Some(Movement::LendingInterest) => api::MovementKind::LendingInterest,
        None => api::MovementKind::Other,
    }
}

/// Which movements to read.
enum Wanted<'a> {
    /// Those of the last month that has any.
    LastMonth,
    /// The dividends and interest of a year.
    Received(i32),
    /// The dividends of a holding.
    Of(&'a str),
}

#[derive(sqlx::FromRow)]
struct MovementRow {
    id: Uuid,
    booked_on: NaiveDate,
    amount_minor: i64,
    description: String,
    history: Option<String>,
    item_type: Option<String>,
    instrument: Option<String>,
    quantity: Option<String>,
    flow: Option<String>,
    saves: bool,
    into_kind: Option<String>,
    into_tracked: Option<bool>,
    other_account: Option<String>,
    other_kind: Option<String>,
    other_tracked: Option<bool>,
}

/// Movements of an account, newest first.
async fn movements(
    db: &mut PgConnection,
    user_id: Uuid,
    account: &AccountRow,
    wanted: &Wanted<'_>,
) -> Result<Vec<api::InvestmentMovement>, ApiError> {
    let (last_month, year, ticker) = match wanted {
        Wanted::LastMonth => (true, None, None),
        Wanted::Received(year) => (false, Some(*year), None),
        Wanted::Of(ticker) => (false, None, Some(*ticker)),
    };
    let rows: Vec<MovementRow> = sqlx::query_as(
        "SELECT t.id, t.booked_on, t.amount_minor, t.description,
                t.raw ->> 'history' AS history, t.raw #>> '{item,type}' AS item_type,
                COALESCE(t.raw #>> '{item,instrument,name}', t.raw #>> '{item,ticker}')
                    AS instrument,
                t.raw #>> '{item,quantity}' AS quantity, f.flow,
                COALESCE(i.type = 'saving', false) AS saves,
                x.kind AS into_kind, x.tracked AS into_tracked,
                o.name AS other_account, o.kind AS other_kind, o.tracked AS other_tracked
         FROM transactions t
         LEFT JOIN transaction_flows f
             ON f.transaction_id = t.id AND f.user_id = t.user_id AND f.source <> 'suggestion'
         LEFT JOIN transaction_plan_items l
             ON l.transaction_id = t.id AND l.user_id = t.user_id AND l.source <> 'suggestion'
         LEFT JOIN plan_items i ON i.id = l.plan_item_id AND i.user_id = l.user_id
         LEFT JOIN transfer_sides s
             ON s.transaction_id = t.id AND s.user_id = t.user_id AND s.review IS NULL
         LEFT JOIN accounts x ON x.id = s.to_account_id AND x.user_id = s.user_id
         LEFT JOIN accounts o ON o.id = s.other_account_id AND o.user_id = s.user_id
         WHERE t.user_id = $1 AND t.account_id = $2 AND t.voided_at IS NULL
           AND (NOT $3 OR date_trunc('month', t.booked_on) = (
                    SELECT date_trunc('month', max(n.booked_on)) FROM transactions n
                    WHERE n.user_id = $1 AND n.account_id = $2 AND n.voided_at IS NULL))
           AND ($4::integer IS NULL OR (extract(year FROM t.booked_on) = $4
                    AND (t.raw ->> 'history' = $6 OR t.raw #>> '{item,type}' = ANY($7))))
           AND ($5::text IS NULL OR (t.raw ->> 'history' = $6 AND t.raw #>> '{item,ticker}' = $5))
         ORDER BY t.booked_on DESC, (t.raw ->> 'at')::timestamptz DESC NULLS LAST, t.id",
    )
    .bind(user_id)
    .bind(account.id)
    .bind(last_month)
    .bind(year)
    .bind(ticker)
    .bind(DIVIDENDS)
    .bind(Movement::INTEREST.map(Movement::as_str))
    .fetch_all(db)
    .await?;
    rows.into_iter().map(|row| movement(row, account)).collect()
}

fn movement(row: MovementRow, account: &AccountRow) -> Result<api::InvestmentMovement, ApiError> {
    use api::MovementKind as Kind;
    let kind = kind_of(row.history.as_deref(), row.item_type.as_deref());
    let flow = flow_of(
        AccountKind::Investment.as_str(),
        row.flow.as_deref(),
        row.into_kind.as_deref().zip(row.into_tracked),
        row.saves,
        row.amount_minor,
    )?;
    let other = row
        .other_kind
        .as_deref()
        .zip(row.other_tracked)
        .map(|(kind, tracked)| place(kind, tracked))
        .transpose()?;
    let here = Place {
        kind: AccountKind::Investment,
        tracked: account.tracked,
    };
    let counts = match flow {
        // Into other savings it stays saved: counted nowhere.
        Flow::Saving if row.amount_minor < 0 => api::MovementCounts::Transfer,
        Flow::Saving => api::MovementCounts::Saving,
        Flow::Transfer => {
            if row.amount_minor < 0 && other.is_some_and(|there| takes_from_savings(here, there)) {
                api::MovementCounts::TakenFromSavings
            } else {
                api::MovementCounts::Transfer
            }
        }
        _ if matches!(kind, Kind::Deposit | Kind::Withdrawal | Kind::Transfer) => {
            api::MovementCounts::Unmatched
        }
        _ => api::MovementCounts::Inside,
    };
    Ok(api::InvestmentMovement {
        id: row.id,
        kind,
        booked_on: row.booked_on,
        amount_minor: row.amount_minor,
        name: row
            .instrument
            .or_else(|| (kind == Kind::Other).then_some(row.description)),
        quantity: row.quantity,
        counts,
        other_account: row.other_account.filter(|_| flow.is_internal()),
    })
}

/* --------------------------------------------------------------- a holding */

#[derive(sqlx::FromRow)]
struct FillRow {
    id: Uuid,
    filled_at: DateTime<Utc>,
    side: String,
    kind: String,
    quantity: String,
    price: String,
    instrument_currency: Option<String>,
    net_value_minor: i64,
    taxes: Value,
}

async fn holding(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam((id, ticker)): PathParam<(Uuid, String)>,
) -> Result<Json<api::HoldingHistory>, ApiError> {
    let mut db = state.pool.acquire().await?;
    let account = find(&mut db, user.id, id).await?;
    let rows: Vec<FillRow> = sqlx::query_as(
        "SELECT id, filled_at, side, kind, quantity::text, price::text, instrument_currency,
                net_value_minor, taxes
         FROM investment_fills
         WHERE user_id = $1 AND account_id = $2 AND ticker = $3
         ORDER BY filled_at DESC, id",
    )
    .bind(user.id)
    .bind(id)
    .bind(&ticker)
    .fetch_all(&mut *db)
    .await?;
    let fills = rows
        .into_iter()
        .map(|row| {
            let (fx_fee_minor, other_fees_minor) = fees(&row.taxes, &account.currency);
            Ok(api::Fill {
                id: row.id,
                at: row.filled_at,
                side: api_side(side_of(&row.side)?),
                corporate: row.kind != "TRADE",
                quantity: row.quantity,
                price: row.price,
                price_currency: row.instrument_currency,
                amount_minor: row.net_value_minor,
                fx_fee_minor,
                other_fees_minor,
            })
        })
        .collect::<Result<_, ApiError>>()?;
    Ok(Json(api::HoldingHistory {
        fills,
        dividends: movements(&mut db, user.id, &account, &Wanted::Of(&ticker)).await?,
    }))
}

/// The fee of changing currency and all the others, positive. One in another
/// currency than the account's is left out: Rahvo doesn't guess a rate.
fn fees(taxes: &Value, currency: &str) -> (i64, i64) {
    let mut fees = (0, 0);
    for tax in taxes.as_array().into_iter().flatten() {
        if tax["currency"].as_str().is_some_and(|c| c != currency) {
            continue;
        }
        let amount = match &tax["quantity"] {
            Value::Number(number) => minor(&number.to_string(), currency).unwrap_or(0).abs(),
            _ => 0,
        };
        if tax["name"] == FX_FEE {
            fees.0 += amount;
        } else {
            fees.1 += amount;
        }
    }
    fees
}

/* --------------------------------------------------------------- dividends */

#[derive(Deserialize)]
struct YearQuery {
    year: Option<i32>,
}

async fn dividends(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    QueryParams(query): QueryParams<YearQuery>,
) -> Result<Json<api::DividendYear>, ApiError> {
    let mut db = state.pool.acquire().await?;
    let account = find(&mut db, user.id, id).await?;
    let year = query.year.unwrap_or_else(|| Local::now().year());
    let mut years: Vec<i32> = sqlx::query_scalar(
        "SELECT DISTINCT extract(year FROM booked_on)::integer FROM transactions
         WHERE user_id = $1 AND account_id = $2 AND voided_at IS NULL
           AND (raw ->> 'history' = $3 OR raw #>> '{item,type}' = ANY($4))",
    )
    .bind(user.id)
    .bind(id)
    .bind(DIVIDENDS)
    .bind(Movement::INTEREST.map(Movement::as_str))
    .fetch_all(&mut *db)
    .await?;
    if !years.contains(&year) {
        years.push(year);
    }
    years.sort_unstable_by(|a, b| b.cmp(a));

    let symbols: Vec<(String, String)> = sqlx::query_as(
        "SELECT DISTINCT COALESCE(raw #>> '{item,instrument,name}', raw #>> '{item,ticker}'),
                raw #>> '{item,ticker}'
         FROM transactions
         WHERE user_id = $1 AND account_id = $2 AND raw ->> 'history' = $3
           AND raw #>> '{item,ticker}' IS NOT NULL",
    )
    .bind(user.id)
    .bind(id)
    .bind(DIVIDENDS)
    .fetch_all(&mut *db)
    .await?;
    let symbols: HashMap<String, String> = symbols.into_iter().collect();

    let payments = movements(&mut db, user.id, &account, &Wanted::Received(year)).await?;
    let mut holdings: Vec<api::HoldingDividends> = Vec::new();
    let mut interest_minor = 0;
    for payment in &payments {
        if payment.kind != api::MovementKind::Dividend {
            interest_minor += payment.amount_minor;
            continue;
        }
        let name = payment.name.clone().unwrap_or_default();
        match holdings.iter_mut().find(|holding| holding.name == name) {
            Some(holding) => {
                holding.payments += 1;
                holding.amount_minor += payment.amount_minor;
            }
            None => holdings.push(api::HoldingDividends {
                symbol: symbols.get(&name).map(|ticker| symbol(ticker).to_owned()),
                name,
                payments: 1,
                amount_minor: payment.amount_minor,
            }),
        }
    }
    holdings.sort_by(|a, b| (b.amount_minor, &a.name).cmp(&(a.amount_minor, &b.name)));
    Ok(Json(api::DividendYear {
        year,
        years,
        currency: account.currency,
        total_minor: payments.iter().map(|payment| payment.amount_minor).sum(),
        holdings,
        interest_minor,
        payments,
    }))
}
