//! Accounts and transactions (spec 01, "Record layer").
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/accounts` | the user's accounts |
//! | `POST /api/accounts` | adds one kept by hand |
//! | `GET /api/transactions?from=&to=` | the newest 500 booked in those days; with `deleted=true`, the deleted ones |
//! | `POST /api/transactions` | writes one by hand |
//! | `PUT /api/transactions/{id}` | edits one written by hand: voids it and writes the one that replaces it |
//! | `DELETE /api/transactions/{id}` | voids one written by hand |
//! | `POST /api/transactions/{id}/restore` | writes a voided one again |
//! | `GET /api/transactions/{id}/history` | what happened to one written by hand |
//! | `PUT /api/transactions/{id}/flow` | says what it is |
//! | `PUT /api/transactions/{id}/plan-item` | links it to a plan item, or to none |
//!
//! `GET /api/transactions` also takes `category=`: a category, with its children,
//! or `none` for the ones that could have one and don't. Giving one is in
//! [`crate::categories`].

use std::collections::HashMap;

use api_types::{
    bank::{AccountGap, GapReason},
    card::CardAccount,
    month as api,
};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post, put},
};
use chrono::{DateTime, Days, NaiveDate, Utc};
use rahvo_domain::{
    category::{Categories, CategoryId, CategoryKind, Refused},
    flow::Flow,
    history::{EventKind, Written, events},
    record::{self, AccountKind},
};
use serde::Deserialize;
use sqlx::PgConnection;
use std::collections::HashSet;
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    cards, categories,
    categorise::{self, Given, given_columns},
    instalments,
    json::{JsonBody, PathParam, QueryParams},
    month::{
        Today,
        load::{account_kind, flow_of, load, unexpected},
    },
    transfers,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/accounts", get(accounts).post(add_account))
        .route("/api/transactions", get(transactions).post(add_transaction))
        .route("/api/transactions/{id}", put(edit).delete(void))
        .route("/api/transactions/{id}/restore", post(restore))
        .route("/api/transactions/{id}/history", get(history))
        .route("/api/transactions/{id}/flow", put(set_flow))
        .route("/api/transactions/{id}/plan-item", put(set_plan_item))
}

#[derive(sqlx::FromRow)]
struct AccountRow {
    id: Uuid,
    name: String,
    kind: String,
    currency: String,
    by_hand: bool,
    connection_id: Option<Uuid>,
    tracked: bool,
    iban: Option<String>,
    balance_minor: Option<i64>,
    transactions: i64,
    last_booked_on: Option<NaiveDate>,
    pending: i64,
    history_start: Option<NaiveDate>,
    balance_off_minor: Option<i64>,
    shared: bool,
    read_at: Option<DateTime<Utc>>,
    cash_minor: Option<i64>,
    invested_minor: Option<i64>,
    holdings: Option<i64>,
    card_end: Option<String>,
    bank_limit_minor: Option<i64>,
    #[sqlx(flatten)]
    card: cards::SettingsRow,
}

#[derive(sqlx::FromRow)]
struct GapRow {
    account_id: Uuid,
    from_on: NaiveDate,
    to_on: NaiveDate,
    reason: String,
    unexplained_minor: Option<i64>,
}

async fn accounts(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<api::Account>>, ApiError> {
    let mut db = state.pool.acquire().await?;
    Ok(Json(list_accounts(&mut db, user.id, None).await?))
}

/// The user's accounts, oldest first, or only the one `only`.
pub(crate) async fn list_accounts(
    db: &mut PgConnection,
    user_id: Uuid,
    only: Option<Uuid>,
) -> Result<Vec<api::Account>, ApiError> {
    // The balance is the latest one given, and what was booked after its day, or
    // written on that same day after it was given.
    let rows: Vec<AccountRow> = sqlx::query_as(
        "SELECT a.id, a.name, a.kind, a.currency, a.by_hand, a.connection_id, a.tracked, a.iban,
                (b.amount_minor + COALESCE(
                    sum(t.amount_minor) FILTER (
                        -- What an investment account is worth is not a sum.
                        WHERE b.balance_type IS DISTINCT FROM 'total' AND (
                              t.booked_on > b.reference_date
                           OR (t.booked_on = b.reference_date AND t.source = 'manual'
                               AND t.created_at > b.created_at))), 0)
                    -- What paid a card kept by hand may only be seen where it left.
                    + COALESCE((SELECT sum(p.amount_minor) FROM card_payments_out p
                                WHERE p.user_id = a.user_id AND p.account_id = a.id
                                  AND p.booked_on > b.reference_date), 0)
                    -- So may what moved on another account kept by hand.
                    + COALESCE((SELECT sum(m.amount_minor) FROM moves_elsewhere m
                                WHERE m.user_id = a.user_id AND m.account_id = a.id
                                  AND m.booked_on > b.reference_date), 0))::bigint
                    AS balance_minor,
                count(t.id) AS transactions, max(t.booked_on) AS last_booked_on,
                (SELECT count(*) FROM pending_transactions p
                 WHERE p.user_id = a.user_id AND p.account_id = a.id) AS pending,
                a.history_start,
                (SELECT r.balance_off_minor FROM sync_runs r
                 WHERE r.user_id = a.user_id AND r.account_id = a.id AND r.error IS NULL
                   AND r.job = 'history'
                 ORDER BY r.finished_at DESC LIMIT 1) AS balance_off_minor,
                a.shared, v.read_at, v.cash_minor, v.invested_minor, v.holdings,
                a.card_end, a.bank_limit_minor, a.credit_limit_minor, a.closing_day, a.due_day, a.pays_from,
                a.card_entry, a.payer_signal_pct, a.total_signal_pct
         FROM accounts a
         LEFT JOIN LATERAL (
             SELECT s.amount_minor, s.reference_date, s.created_at, s.balance_type
             FROM balance_snapshots s
             WHERE s.account_id = a.id AND s.user_id = a.user_id AND s.anchor
             ORDER BY s.reference_date DESC, s.created_at DESC LIMIT 1) b ON true
         -- The parts of a total, read at the same moment.
         LEFT JOIN LATERAL (
             SELECT b.created_at AS read_at,
                    max(s.amount_minor) FILTER (WHERE s.balance_type = 'cash') AS cash_minor,
                    max(s.amount_minor) FILTER (WHERE s.balance_type = 'investments')
                        AS invested_minor,
                    (SELECT count(*) FROM position_snapshots p
                     WHERE p.user_id = a.user_id AND p.account_id = a.id
                       AND p.fetched_at = b.created_at) AS holdings
             FROM balance_snapshots s
             WHERE s.user_id = a.user_id AND s.account_id = a.id AND s.created_at = b.created_at
               AND b.balance_type = 'total'
             HAVING count(*) > 0) v ON true
         LEFT JOIN transactions t
             ON t.account_id = a.id AND t.user_id = a.user_id AND t.voided_at IS NULL
         WHERE a.user_id = $1 AND ($2::uuid IS NULL OR a.id = $2)
         GROUP BY a.id, b.amount_minor, b.reference_date, b.created_at, b.balance_type,
                  v.read_at, v.cash_minor, v.invested_minor, v.holdings
         ORDER BY a.created_at, a.id",
    )
    .bind(user_id)
    .bind(only)
    .fetch_all(&mut *db)
    .await?;
    let mut gaps = gaps(db, user_id).await?;
    rows.into_iter()
        .map(|row| {
            let kind = account_kind(&row.kind)?;
            Ok(api::Account {
                id: row.id,
                name: row.name,
                kind: api_kind(kind),
                currency: row.currency,
                by_hand: row.by_hand,
                connection_id: row.connection_id,
                tracked: row.tracked,
                iban: row.iban,
                balance_minor: row.balance_minor,
                transactions: u32::try_from(row.transactions).unwrap_or(u32::MAX),
                last_booked_on: row.last_booked_on,
                pending: u32::try_from(row.pending).unwrap_or(u32::MAX),
                history_start: row.history_start,
                balance_off_minor: row.balance_off_minor.filter(|off| *off != 0),
                shared: row.shared,
                gaps: gaps.remove(&row.id).unwrap_or_default(),
                investment: match (row.read_at, row.cash_minor, row.invested_minor) {
                    (Some(read_at), Some(cash_minor), Some(invested_minor)) => {
                        Some(api::InvestmentValue {
                            read_at,
                            cash_minor,
                            invested_minor,
                            holdings: u32::try_from(row.holdings.unwrap_or(0)).unwrap_or(u32::MAX),
                        })
                    }
                    _ => None,
                },
                card: match kind {
                    AccountKind::CreditCard => Some(CardAccount {
                        number_end: row.card_end,
                        bank_limit_minor: row.bank_limit_minor,
                        settings: row.card.into_api()?,
                    }),
                    _ => None,
                },
            })
        })
        .collect()
}

/// The days missing from each of the user's accounts, oldest first.
async fn gaps(
    db: &mut PgConnection,
    user_id: Uuid,
) -> Result<HashMap<Uuid, Vec<AccountGap>>, ApiError> {
    let rows: Vec<GapRow> = sqlx::query_as(
        "SELECT account_id, from_on, to_on, reason, unexplained_minor FROM account_gaps
         WHERE user_id = $1 ORDER BY from_on, to_on",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let mut gaps: HashMap<Uuid, Vec<AccountGap>> = HashMap::new();
    for row in rows {
        gaps.entry(row.account_id).or_default().push(AccountGap {
            from: row.from_on,
            to: row.to_on,
            reason: match row.reason.as_str() {
                "consent_lapsed" => GapReason::ConsentLapsed,
                "not_synced" => GapReason::NotSynced,
                "missing_movement" => GapReason::MissingMovement,
                other => return Err(unexpected("gap reason", other)),
            },
            unexplained_minor: row.unexplained_minor,
        });
    }
    Ok(gaps)
}

pub(crate) fn api_kind(kind: AccountKind) -> api::AccountKind {
    match kind {
        AccountKind::Checking => api::AccountKind::Checking,
        AccountKind::Savings => api::AccountKind::Savings,
        AccountKind::Investment => api::AccountKind::Investment,
        AccountKind::CreditCard => api::AccountKind::CreditCard,
        AccountKind::MealCard => api::AccountKind::MealCard,
    }
}

/// A meal card comes from its connection (spec 10): it isn't added, nor made
/// from another account, by hand.
pub(crate) fn meal_card_by_hand(kind: api::AccountKind) -> Result<(), ApiError> {
    if kind == api::AccountKind::MealCard {
        return Err(meal_card_by_hand_error());
    }
    Ok(())
}

/// What [`meal_card_by_hand`] answers, also when a meal card's kind would change.
pub(crate) fn meal_card_by_hand_error() -> ApiError {
    ApiError::new(
        StatusCode::UNPROCESSABLE_ENTITY,
        "meal_card_by_hand",
        "A meal card account comes from connecting the card, and stays one",
    )
}

pub(crate) fn domain_kind(kind: api::AccountKind) -> AccountKind {
    match kind {
        api::AccountKind::Checking => AccountKind::Checking,
        api::AccountKind::Savings => AccountKind::Savings,
        api::AccountKind::Investment => AccountKind::Investment,
        api::AccountKind::CreditCard => AccountKind::CreditCard,
        api::AccountKind::MealCard => AccountKind::MealCard,
    }
}

async fn add_account(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Today>,
    JsonBody(body): JsonBody<api::NewAccount>,
) -> Result<(StatusCode, Json<api::Account>), ApiError> {
    let mut tx = state.pool.begin().await?;
    let id = open_account(&mut tx, user.id, &body, query.day()?).await?;
    transfers::recompute(&mut tx, user.id).await?;
    let account = list_accounts(&mut tx, user.id, Some(id))
        .await?
        .pop()
        .ok_or_else(ApiError::internal)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(account)))
}

/// Adds an account kept by hand, with what it holds on that day. Its transfers
/// are still to be worked out.
pub(crate) async fn open_account(
    db: &mut PgConnection,
    user_id: Uuid,
    new: &api::NewAccount,
    today: NaiveDate,
) -> Result<Uuid, ApiError> {
    let name = record::name(&new.name)?;
    meal_card_by_hand(new.kind)?;
    let currency = record::currency(&new.currency)?;
    let balance_minor = new.balance_minor.map(record::balance).transpose()?;
    let iban = record::iban(new.iban.as_deref())?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO accounts (user_id, name, kind, currency, by_hand, iban)
         VALUES ($1, $2, $3, $4, true, $5) RETURNING id",
    )
    .bind(user_id)
    .bind(&name)
    .bind(domain_kind(new.kind).as_str())
    .bind(&currency)
    .bind(&iban)
    .fetch_one(&mut *db)
    .await?;
    if let Some(amount) = balance_minor {
        sqlx::query(
            "INSERT INTO balance_snapshots
                 (user_id, account_id, source, amount_minor, currency, reference_date)
             VALUES ($1, $2, 'manual', $3, $4, $5)",
        )
        .bind(user_id)
        .bind(id)
        .bind(amount)
        .bind(&currency)
        .bind(today)
        .execute(&mut *db)
        .await?;
    }
    if let Some(card) = &new.card {
        cards::set(db, user_id, id, card).await?;
    }
    Ok(id)
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    account_id: Uuid,
    kind: String,
    source: String,
    booked_on: NaiveDate,
    amount_minor: i64,
    currency: String,
    description: String,
    counterparty_name: Option<String>,
    flow: Option<String>,
    plan_item_id: Option<Uuid>,
    created_at: DateTime<Utc>,
    voided_at: Option<DateTime<Utc>>,
    saves: bool,
    transfer_into: Option<String>,
    transfer_into_tracked: Option<bool>,
    other_account_id: Option<Uuid>,
    other_transaction_id: Option<Uuid>,
    other_booked_on: Option<NaiveDate>,
    in_transit: Option<bool>,
    transfer_source: Option<String>,
    rule_id: Option<Uuid>,
    confidence_pct: Option<i32>,
    outside_plan: bool,
    meal_at: Option<DateTime<Utc>>,
    meal_balance_minor: Option<i64>,
    meal_mcc: Option<String>,
    #[sqlx(flatten)]
    given: Given,
}

impl Row {
    fn into_api(self, categories: &Categories) -> Result<api::Transaction, ApiError> {
        let row = self;
        let flow = flow_of(
            &row.kind,
            row.flow.as_deref(),
            row.transfer_into.as_deref().zip(row.transfer_into_tracked),
            row.saves,
            row.amount_minor,
        )?;
        let given = row.given.category()?;
        // What takes no category is asked none.
        let suggestion = match CategoryKind::of(flow) {
            Some(_) => row.given.suggestion(categories)?,
            None => None,
        };
        let category = given.and_then(|given| categories.counted(given, flow));
        // Called something else since, it is no transfer to show.
        let transfer = row
            .other_account_id
            .filter(|_| flow.is_internal())
            .map(|account_id| api::TransactionTransfer {
                account_id,
                transaction_id: row.other_transaction_id,
                booked_on: row.other_booked_on,
                auto: row.transfer_source.as_deref() != Some("user"),
                rule_id: row.rule_id,
                in_transit: row.in_transit.unwrap_or(false),
                confidence_pct: row.confidence_pct.and_then(|pct| u32::try_from(pct).ok()),
            });
        Ok(api::Transaction {
            id: row.id,
            account_id: row.account_id,
            manual: row.source == "manual",
            deleted: row.voided_at.is_some(),
            main_income: false,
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
            outside_plan: row.outside_plan,
            category_item_id: None,
            category: category.map(|id| id.to_string()),
            idle_category: given
                .filter(|_| category.is_none())
                .map(|given| categories.resolve(given).to_string()),
            category_rule_id: row.given.rule(),
            suggestion,
            transfer,
            meal_card: row
                .meal_at
                .zip(row.meal_balance_minor)
                .map(|(at, balance_minor)| api::MealCardMovement {
                    at,
                    balance_minor,
                    mcc: row.meal_mcc,
                }),
        })
    }
}

/// The columns of a [`Row`], from `transactions t` and what was said about it.
macro_rules! select_rows {
    ($from:literal, $rest:literal) => {
        concat!(
            "SELECT t.id, t.account_id, a.kind, t.source, t.booked_on, t.amount_minor, t.currency,
                    t.description, t.counterparty_name, t.created_at, t.voided_at,
                    f.flow, l.plan_item_id, COALESCE(i.type = 'saving', false) AS saves,
                    x.kind AS transfer_into, x.tracked AS transfer_into_tracked,
                    s.other_account_id, s.other_transaction_id,
                    s.other_booked_on, s.in_transit, s.source AS transfer_source,
                    s.rule_id, s.confidence_pct,
                    (l.transaction_id IS NOT NULL AND l.plan_item_id IS NULL) AS outside_plan,
                    CASE WHEN a.kind = 'meal_card' THEN (t.raw ->> 'at')::timestamptz END
                        AS meal_at,
                    CASE WHEN a.kind = 'meal_card' THEN (t.raw ->> 'balance_minor')::bigint END
                        AS meal_balance_minor,
                    CASE WHEN a.kind = 'meal_card' THEN NULLIF(t.raw #>> '{movement,mcc}', '0') END
                        AS meal_mcc, ",
            given_columns!(),
            " FROM ",
            $from,
            " t
             JOIN accounts a ON a.id = t.account_id AND a.user_id = t.user_id
             LEFT JOIN transaction_flows f
                 ON f.transaction_id = t.id AND f.user_id = t.user_id AND f.source <> 'suggestion'
             LEFT JOIN transaction_plan_items l
                 ON l.transaction_id = t.id AND l.user_id = t.user_id
                     AND l.source <> 'suggestion'
             LEFT JOIN plan_items i ON i.id = l.plan_item_id AND i.user_id = l.user_id
             LEFT JOIN transfer_sides s
                 ON s.transaction_id = t.id AND s.user_id = t.user_id AND s.review IS NULL
             LEFT JOIN accounts x ON x.id = s.to_account_id AND x.user_id = s.user_id
             LEFT JOIN transaction_categories c
                 ON c.transaction_id = t.id AND c.user_id = t.user_id ",
            $rest
        )
    };
}

/// The user's transactions, newest first: one by its id, or the ones booked
/// between two days. Either the ones that count, or the deleted ones; one that
/// another replaced is neither.
async fn find(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Option<Uuid>,
    query: &Listed,
) -> Result<Vec<api::Transaction>, ApiError> {
    // Whether a category counts depends on what the transaction is, which is
    // worked out below.
    let limit = query.category.is_none().then_some(LISTED);
    let rows: Vec<Row> = sqlx::query_as(select_rows!(
        "transactions",
        "WHERE t.user_id = $1
           AND (t.voided_at IS NOT NULL) = $5
           AND ($2::uuid IS NULL OR t.id = $2)
           AND ($3::date IS NULL OR t.booked_on >= $3)
           AND ($4::date IS NULL OR t.booked_on <= $4)
           AND NOT EXISTS (SELECT 1 FROM transactions n
                           WHERE n.replaces_id = t.id AND n.user_id = t.user_id)
         ORDER BY t.booked_on DESC, t.created_at DESC, t.id
         LIMIT $6"
    ))
    .bind(user_id)
    .bind(id)
    .bind(query.from)
    .bind(query.to)
    .bind(query.deleted)
    .bind(limit.map(|limit| limit as i64))
    .fetch_all(&mut *db)
    .await?;
    if rows.is_empty() && query.category.is_none() {
        return Ok(Vec::new());
    }
    // Every date a user can be at has begun by the server's tomorrow.
    let today = Utc::now().date_naive() + Days::new(1);
    let loaded = load(db, user_id, today, None).await?;
    let arrivals = loaded.arrivals();
    let categories = &loaded.ledger.categories;
    let wanted = query
        .category
        .as_deref()
        .map(|filter| Wanted::parse(filter, categories))
        .transpose()?;
    let mut listed = Vec::new();
    for row in rows {
        let mut transaction = row.into_api(categories)?;
        if wanted
            .as_ref()
            .is_some_and(|wanted| !wanted.shows(&transaction))
        {
            continue;
        }
        transaction.main_income = arrivals.contains(&transaction.id);
        transaction.category_item_id = loaded.category_items.get(&transaction.id).copied();
        listed.push(transaction);
        if listed.len() == LISTED {
            break;
        }
    }
    Ok(listed)
}

/// The most transactions a list has.
const LISTED: usize = 500;

/// What `category=` asks for.
enum Wanted {
    Uncategorised,
    /// One and its children.
    In(HashSet<String>),
}

impl Wanted {
    fn parse(filter: &str, known: &Categories) -> Result<Self, ApiError> {
        if filter == "none" {
            return Ok(Self::Uncategorised);
        }
        let id = categories::known(known, filter)?;
        Ok(Self::In(
            known.family(id).iter().map(CategoryId::to_string).collect(),
        ))
    }

    fn shows(&self, transaction: &api::Transaction) -> bool {
        match (self, &transaction.category) {
            (Self::Uncategorised, category) => {
                category.is_none()
                    && matches!(transaction.flow, api::Flow::Expense | api::Flow::Income)
            }
            (Self::In(family), Some(category)) => family.contains(category),
            (Self::In(_), None) => false,
        }
    }
}

async fn find_one(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<api::Transaction, ApiError> {
    find(db, user_id, Some(id), &Listed::default())
        .await?
        .pop()
        .ok_or_else(no_transaction)
}

#[derive(Default, Deserialize)]
struct Listed {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    #[serde(default)]
    deleted: bool,
    category: Option<String>,
}

async fn transactions(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Listed>,
) -> Result<Json<Vec<api::Transaction>>, ApiError> {
    for day in [query.from, query.to].into_iter().flatten() {
        record::date(day)?;
    }
    let mut db = state.pool.acquire().await?;
    Ok(Json(find(&mut db, user.id, None, &query).await?))
}

async fn add_transaction(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<api::NewTransaction>,
) -> Result<(StatusCode, Json<api::Transaction>), ApiError> {
    let mut tx = state.pool.begin().await?;
    let id = add(&mut tx, user.id, &body).await?;
    let transaction = find_one(&mut tx, user.id, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(transaction)))
}

/// Writes a transaction by hand: `POST /api/transactions` and its preview.
pub(crate) async fn add(
    db: &mut PgConnection,
    user_id: Uuid,
    new: &api::NewTransaction,
) -> Result<Uuid, ApiError> {
    let id = write(db, user_id, new, None).await?;
    transfers::recompute(db, user_id).await?;
    Ok(id)
}

/// Writes one by hand again, in the place of `old`: `PUT /api/transactions/{id}`
/// and its preview.
pub(crate) async fn replace(
    db: &mut PgConnection,
    user_id: Uuid,
    old: Uuid,
    new: &api::NewTransaction,
) -> Result<Uuid, ApiError> {
    void_one(db, user_id, old).await?;
    let id = write(db, user_id, new, Some(old)).await?;
    if new.category.is_none() {
        copy_category(db, user_id, old, id).await?;
    }
    transfers::carry_over(db, user_id, old, id).await?;
    instalments::carry_over(db, user_id, old, id).await?;
    transfers::recompute(db, user_id).await?;
    Ok(id)
}

/// Voids one written by hand: `DELETE /api/transactions/{id}` and its preview.
pub(crate) async fn delete(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    void_one(db, user_id, id).await?;
    transfers::recompute(db, user_id).await
}

/// Writes a transaction by hand, in the place of the voided one it `replaces`.
async fn write(
    db: &mut PgConnection,
    user_id: Uuid,
    new: &api::NewTransaction,
    replaces: Option<Uuid>,
) -> Result<Uuid, ApiError> {
    let booked_on = record::date(new.booked_on)?;
    let amount_minor = record::moved(new.amount_minor)?;
    let description = record::optional_text(Some(&new.description))?.unwrap_or_default();
    let counterparty = record::optional_text(new.counterparty_name.as_deref())?;
    let flow = new.flow.map(settable).transpose()?;

    let (by_hand, kind): (bool, String) =
        sqlx::query_as("SELECT by_hand, kind FROM accounts WHERE id = $1 AND user_id = $2")
            .bind(new.account_id)
            .bind(user_id)
            .fetch_optional(&mut *db)
            .await?
            .ok_or_else(|| ApiError::not_found("No such account"))?;
    if !by_hand {
        return Err(ApiError::conflict(
            "account_synced",
            "The bank fills in this account: nothing can be written on it by hand",
        ));
    }
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO transactions
             (user_id, account_id, currency, source, booked_on, amount_minor, description,
              counterparty_name, replaces_id)
         SELECT user_id, id, currency, 'manual', $3, $4, $5, $6, $7
         FROM accounts WHERE id = $1 AND user_id = $2
         RETURNING id",
    )
    .bind(new.account_id)
    .bind(user_id)
    .bind(booked_on)
    .bind(amount_minor)
    .bind(description)
    .bind(counterparty)
    .bind(replaces)
    .fetch_one(&mut *db)
    .await?;
    let default = Flow::by_default(account_kind(&kind)?, amount_minor);
    if let Some(flow) = flow.filter(|flow| *flow != default) {
        say_flow(db, user_id, id, flow).await?;
    }
    link(db, user_id, id, new.plan_item_id, new.outside_plan).await?;
    if let Some(Some(category)) = &new.category {
        // Something that takes no category is refused one, except here: the form
        // says both at once.
        let flow = flow.unwrap_or(default);
        if CategoryKind::of(flow).is_some() {
            let categories = categories::load(db, user_id).await?;
            let category = categories::known(&categories, category)?;
            if categories.counted(category, flow).is_none() {
                return Err(Refused::WrongKind.into());
            }
            categorise::write(db, user_id, &[(id, Some(category))]).await?;
        }
    }
    Ok(id)
}

/// The category the user chose for a transaction goes to the one that takes its
/// place.
async fn copy_category(
    db: &mut PgConnection,
    user_id: Uuid,
    from: Uuid,
    to: Uuid,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO transaction_categories
             (transaction_id, user_id, category_id, category_key, source)
         SELECT $3, user_id, category_id, category_key, source FROM transaction_categories
         WHERE transaction_id = $1 AND user_id = $2 AND source = 'user'",
    )
    .bind(from)
    .bind(user_id)
    .bind(to)
    .execute(db)
    .await?;
    Ok(())
}

async fn edit(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::NewTransaction>,
) -> Result<Json<api::Transaction>, ApiError> {
    let mut tx = state.pool.begin().await?;
    let id = replace(&mut tx, user.id, id, &body).await?;
    let transaction = find_one(&mut tx, user.id, id).await?;
    tx.commit().await?;
    Ok(Json(transaction))
}

async fn void(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    delete(&mut tx, user.id, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The record is insert-only: one written by hand is marked void, and the
/// database refuses any other change.
async fn void_one(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    let voided = sqlx::query(
        "UPDATE transactions SET voided_at = now()
         WHERE id = $1 AND user_id = $2 AND source = 'manual' AND voided_at IS NULL",
    )
    .bind(id)
    .bind(user_id)
    .execute(&mut *db)
    .await?
    .rows_affected();
    if voided == 1 {
        return Ok(());
    }
    must_count(db, user_id, id).await?;
    Err(ApiError::conflict(
        "transaction_imported",
        "The bank reported this transaction, so it can't be changed or removed: ignore it instead",
    ))
}

/// Writes a voided transaction again, with what was said about it.
async fn restore(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<(StatusCode, Json<api::Transaction>), ApiError> {
    let mut tx = state.pool.begin().await?;
    let again: Uuid = sqlx::query_scalar(
        "INSERT INTO transactions
             (user_id, account_id, currency, source, booked_on, value_on, amount_minor,
              description, counterparty_name, counterparty_iban, replaces_id)
         SELECT user_id, account_id, currency, source, booked_on, value_on, amount_minor,
                description, counterparty_name, counterparty_iban, id
         FROM transactions WHERE id = $1 AND user_id = $2 AND voided_at IS NOT NULL
         ON CONFLICT (replaces_id) DO NOTHING
         RETURNING id",
    )
    .bind(id)
    .bind(user.id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(no_transaction)?;
    for copy in [
        "INSERT INTO transaction_flows (transaction_id, user_id, flow, source)
         SELECT $3, user_id, flow, source FROM transaction_flows
         WHERE transaction_id = $1 AND user_id = $2",
        "INSERT INTO transaction_plan_items (transaction_id, user_id, plan_item_id, source)
         SELECT $3, user_id, plan_item_id, source FROM transaction_plan_items
         WHERE transaction_id = $1 AND user_id = $2",
    ] {
        sqlx::query(copy)
            .bind(id)
            .bind(user.id)
            .bind(again)
            .execute(&mut *tx)
            .await?;
    }
    copy_category(&mut tx, user.id, id, again).await?;
    transfers::carry_over(&mut tx, user.id, id, again).await?;
    instalments::carry_over(&mut tx, user.id, id, again).await?;
    transfers::recompute(&mut tx, user.id).await?;
    let transaction = find_one(&mut tx, user.id, again).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(transaction)))
}

/// Empty for one the bank reported: nothing was written by hand.
async fn history(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<Json<Vec<api::TransactionEvent>>, ApiError> {
    let mut db = state.pool.acquire().await?;
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "WITH RECURSIVE chain AS (
             SELECT t.*, 0 AS back FROM transactions t WHERE t.id = $1 AND t.user_id = $2
             UNION ALL
             SELECT t.*, c.back + 1 FROM transactions t
             JOIN chain c ON t.id = c.replaces_id AND t.user_id = c.user_id
         ) ",
        select_rows!("chain", "ORDER BY t.back DESC")
    ))
    .bind(id)
    .bind(user.id)
    .fetch_all(&mut *db)
    .await?;
    let categories = categories::load(&mut db, user.id).await?;
    match rows.first() {
        None => return Err(no_transaction()),
        Some(row) if row.source != "manual" => return Ok(Json(Vec::new())),
        Some(_) => {}
    }
    let written: Vec<Written> = rows
        .iter()
        .map(|row| Written {
            at: row.created_at,
            voided_at: row.voided_at,
        })
        .collect();
    let transactions: Vec<api::Transaction> = rows
        .into_iter()
        .map(|row| {
            // What was written and said, not what Rahvo matched it with since.
            Row {
                transfer_into: None,
                transfer_into_tracked: None,
                other_account_id: None,
                given: row.given.by_user(),
                ..row
            }
            .into_api(&categories)
        })
        .collect::<Result<_, _>>()?;
    Ok(Json(
        events(&written)
            .into_iter()
            .map(|event| api::TransactionEvent {
                kind: match event.kind {
                    EventKind::Written => api::TransactionEventKind::Written,
                    EventKind::Edited => api::TransactionEventKind::Edited,
                    EventKind::Deleted => api::TransactionEventKind::Deleted,
                    EventKind::Restored => api::TransactionEventKind::Restored,
                },
                at: event.at,
                transaction: transactions[event.row].clone(),
            })
            .collect(),
    ))
}

/// What the user may say a transaction is.
fn settable(flow: api::Flow) -> Result<Flow, ApiError> {
    match flow {
        api::Flow::Income => Ok(Flow::Income),
        api::Flow::Expense => Ok(Flow::Expense),
        api::Flow::Transfer => Ok(Flow::Transfer),
        api::Flow::Ignored => Ok(Flow::Ignored),
        api::Flow::Saving => Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "flow_derived",
            "Saving is worked out from where the money went: link it to a saving item instead",
        )),
    }
}

/// The transaction exists and was not voided.
async fn must_count(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    let counts: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM transactions
                        WHERE id = $1 AND user_id = $2 AND voided_at IS NULL)",
    )
    .bind(id)
    .bind(user_id)
    .fetch_one(db)
    .await?;
    if counts {
        Ok(())
    } else {
        Err(no_transaction())
    }
}

async fn set_flow(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::FlowRequest>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    set_flow_of(&mut tx, user.id, id, body.flow).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Says what a transaction is: `PUT /api/transactions/{id}/flow` and its preview.
pub(crate) async fn set_flow_of(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    flow: api::Flow,
) -> Result<(), ApiError> {
    let flow = settable(flow)?;
    must_count(db, user_id, id).await?;
    say_flow(db, user_id, id, flow).await?;
    transfers::recompute(db, user_id).await
}

async fn say_flow(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    flow: Flow,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO transaction_flows (transaction_id, user_id, flow, source)
         SELECT id, user_id, $3, 'user' FROM transactions WHERE id = $1 AND user_id = $2
         ON CONFLICT (transaction_id) DO UPDATE SET flow = excluded.flow, source = 'user'",
    )
    .bind(id)
    .bind(user_id)
    .bind(flow.as_str())
    .execute(db)
    .await?;
    Ok(())
}

async fn set_plan_item(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::PlanItemLinkRequest>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    link_to(&mut tx, user.id, id, body.plan_item_id, body.outside_plan).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Links a transaction to a plan item, or to none:
/// `PUT /api/transactions/{id}/plan-item` and its preview.
pub(crate) async fn link_to(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    item: Option<Uuid>,
    outside_plan: bool,
) -> Result<(), ApiError> {
    must_count(db, user_id, id).await?;
    sqlx::query("DELETE FROM transaction_plan_items WHERE transaction_id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(&mut *db)
        .await?;
    link(db, user_id, id, item, outside_plan).await?;
    transfers::recompute(db, user_id).await
}

/// Links a transaction that has no link yet. Without an item, only that it is
/// `outside_plan` is worth a row.
async fn link(
    db: &mut PgConnection,
    user_id: Uuid,
    transaction: Uuid,
    item: Option<Uuid>,
    outside_plan: bool,
) -> Result<(), ApiError> {
    if item.is_none() && !outside_plan {
        return Ok(());
    }
    let linked = sqlx::query(
        "INSERT INTO transaction_plan_items (transaction_id, user_id, plan_item_id, source)
         SELECT $1, $2, $3, 'user'
         WHERE $3 IS NULL
            OR EXISTS (SELECT 1 FROM plan_items WHERE id = $3 AND user_id = $2)",
    )
    .bind(transaction)
    .bind(user_id)
    .bind(item)
    .execute(db)
    .await?
    .rows_affected();
    if linked == 0 {
        return Err(ApiError::not_found("No such plan item"));
    }
    Ok(())
}

pub(crate) fn no_transaction() -> ApiError {
    ApiError::not_found("No such transaction")
}
