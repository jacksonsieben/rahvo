//! Credit cards (docs/spec/07-credit-cards.md). The rules are in
//! `rahvo_domain::card`; this reads what they need, and stores what the user says
//! of a card and the closing dates they moved.
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/cards` | the user's cards, each with the statement to look at |
//! | `GET /api/cards/{id}?statement=` | a card, with that statement or the one to look at |
//! | `PUT /api/cards/{id}` | its limit, its days, what pays it and how it is written |
//! | `PUT /api/cards/{id}/closings/{month}` | that statement closed on another day |
//! | `DELETE /api/cards/{id}/closings/{month}` | back to the usual day |
//! | `POST /api/cards/{id}/closings/{month}/preview` | what moving it would change; nothing is saved |
//!
//! A statement is known by the 1st day of the month it usually closes in. All but
//! `PUT /api/cards/{id}` and `DELETE` take `?today=`, as the month does.

use std::collections::{HashMap, HashSet};

use api_types::{card as api, instalment::InstalmentOf, month::Account};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post, put},
};
use chrono::NaiveDate;
use rahvo_domain::{
    card::{self, Calendar, Line, LineKind, Moves, Statement, Status, Terms, statements},
    flow::Flow,
    instalment::{Instalments, Plan, Purchase},
    record, transfer,
};
use serde::Deserialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    instalments::{self, Said},
    json::{JsonBody, PathParam, QueryParams},
    month::{
        Today,
        load::{flow_of, load, unexpected},
    },
    record::list_accounts,
    transfers,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/cards", get(list))
        .route("/api/cards/{id}", get(view).put(change))
        .route(
            "/api/cards/{id}/closings/{month}",
            put(move_closing).delete(usual_closing),
        )
        .route("/api/cards/{id}/closings/{month}/preview", post(preview))
}

/* ------------------------------------------------------------- settings */

/// The columns of `accounts` that are a card's settings.
#[derive(sqlx::FromRow)]
pub(crate) struct SettingsRow {
    credit_limit_minor: Option<i64>,
    closing_day: Option<i32>,
    due_day: Option<i32>,
    pays_from: Option<Uuid>,
    card_entry: String,
    payer_signal_pct: i32,
    total_signal_pct: i32,
}

impl SettingsRow {
    pub(crate) fn into_api(self) -> Result<api::CardSettings, ApiError> {
        Ok(api::CardSettings {
            credit_limit_minor: self.credit_limit_minor,
            closing_day: self.closing_day.map(number).transpose()?,
            due_day: self.due_day.map(number).transpose()?,
            pays_from: self.pays_from,
            entry: match self.card_entry.as_str() {
                "purchases" => api::CardEntry::Purchases,
                "statements" => api::CardEntry::Statements,
                other => return Err(unexpected("card entry", other)),
            },
            payer_signal_pct: number(self.payer_signal_pct)?,
            total_signal_pct: number(self.total_signal_pct)?,
        })
    }
}

fn number(value: i32) -> Result<u32, ApiError> {
    u32::try_from(value).map_err(|_| unexpected("card setting", &value.to_string()))
}

/// What a signal of a card's payment is worth.
fn signal(pct: u32) -> Result<i32, ApiError> {
    i32::try_from(pct)
        .ok()
        .filter(|pct| (0..=100).contains(pct))
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::BAD_REQUEST,
                "signal_invalid",
                "A signal is worth between 0 and 100 percent",
            )
        })
}

/// Keeps what the user says of a card.
pub(crate) async fn set(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    settings: &api::CardSettings,
) -> Result<(), ApiError> {
    let limit = settings
        .credit_limit_minor
        .map(record::planned)
        .transpose()?;
    let payer_signal = signal(settings.payer_signal_pct)?;
    let total_signal = signal(settings.total_signal_pct)?;
    let stored = |day: Option<u32>| day.and_then(|day| i32::try_from(day).ok());
    let closing_day = stored(record::closing_day(settings.closing_day)?);
    let due_day = stored(record::due_day(settings.due_day)?);
    if let Some(payer) = settings.pays_from {
        let pays: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM accounts
                            WHERE user_id = $1 AND id = $2 AND id <> $3
                              AND kind <> 'credit_card')",
        )
        .bind(user_id)
        .bind(payer)
        .bind(id)
        .fetch_one(&mut *db)
        .await?;
        if !pays {
            return Err(ApiError::not_found("No such account to pay the card from"));
        }
    }
    let changed = sqlx::query(
        "UPDATE accounts SET credit_limit_minor = $3, closing_day = $4, due_day = $5,
                             pays_from = $6, card_entry = $7, payer_signal_pct = $8,
                             total_signal_pct = $9
         WHERE user_id = $1 AND id = $2 AND kind = 'credit_card'",
    )
    .bind(user_id)
    .bind(id)
    .bind(limit)
    .bind(closing_day)
    .bind(due_day)
    .bind(settings.pays_from)
    .bind(match settings.entry {
        api::CardEntry::Purchases => "purchases",
        api::CardEntry::Statements => "statements",
    })
    .bind(payer_signal)
    .bind(total_signal)
    .execute(db)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(no_card());
    }
    Ok(())
}

/// `from` is merged into `to`, which takes what the bank said of the card, and
/// its place as the account that pays others.
pub(crate) async fn move_account(
    db: &mut PgConnection,
    user_id: Uuid,
    from: Uuid,
    to: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE accounts a
         SET card_end = COALESCE(b.card_end, a.card_end),
             bank_limit_minor = COALESCE(b.bank_limit_minor, a.bank_limit_minor),
             credit_limit_minor = COALESCE(b.credit_limit_minor, a.credit_limit_minor)
         FROM accounts b
         WHERE a.user_id = $1 AND a.id = $3 AND b.user_id = $1 AND b.id = $2",
    )
    .bind(user_id)
    .bind(from)
    .bind(to)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "UPDATE accounts SET pays_from = $3 WHERE user_id = $1 AND pays_from = $2 AND id <> $3",
    )
    .bind(user_id)
    .bind(from)
    .bind(to)
    .execute(db)
    .await?;
    Ok(())
}

fn no_card() -> ApiError {
    ApiError::not_found("No such credit card")
}

/* -------------------------------------------------------------- reading */

#[derive(sqlx::FromRow)]
pub(crate) struct CardRow {
    pub id: Uuid,
    pub name: String,
    pub currency: String,
    pub tracked: bool,
    closing_day: Option<i32>,
    due_day: Option<i32>,
    pays_from: Option<Uuid>,
    payer_signal_pct: i32,
    total_signal_pct: i32,
    /// The first day a balance of it is of, or the one it was added.
    since: NaiveDate,
}

#[derive(sqlx::FromRow)]
struct LineRow {
    id: Uuid,
    account_id: Uuid,
    counts_on: NaiveDate,
    booked_on: NaiveDate,
    amount_minor: i64,
    description: String,
    counterparty_name: Option<String>,
    flow: Option<String>,
    transfer_into: Option<String>,
    transfer_into_tracked: Option<bool>,
}

/// A card and all that its statements are worked out from.
pub(crate) struct Card {
    pub row: CardRow,
    /// Without its two days it has no statements.
    pub calendar: Calendar,
    /// Its transactions, and its payments that are only seen leaving another
    /// account.
    lines: Vec<Line>,
    /// How to show the transaction of each line.
    labels: HashMap<Uuid, Label>,
    /// The expenses, which may be paid in instalments.
    pub purchases: Vec<Purchase>,
    /// What the user said of them.
    pub said: Said,
    /// The money in that the user called something other than a payment.
    refunds: HashSet<Uuid>,
}

struct Label {
    name: String,
    booked_on: NaiveDate,
}

impl Card {
    pub fn instalments(&self, calendar: &Calendar, today: NaiveDate) -> Instalments {
        let plans: Vec<Plan> = self
            .said
            .plans
            .iter()
            .map(|(plan, _)| plan.clone())
            .collect();
        Instalments::of(
            &plans,
            &self.said.declined,
            &self.purchases,
            calendar,
            today,
        )
    }

    /// Its statements, if it closed when `calendar` says.
    fn statements(&self, calendar: &Calendar, today: NaiveDate) -> Vec<Statement> {
        let Some(terms) = calendar.terms else {
            return Vec::new();
        };
        let lines = self.instalments(calendar, today).billed(&self.lines);
        statements(terms, &calendar.moves, &lines, today)
    }

    /// What is owed on it, when `account` (the card's) has a balance.
    fn owed(
        &self,
        account: Option<&Account>,
        all: &[Statement],
        today: NaiveDate,
    ) -> Option<api::CardOwed> {
        let account = account?;
        let to_come = self.instalments(&self.calendar, today).to_come();
        let owed = card::owed(
            account.balance_minor?,
            !account.by_hand,
            all,
            to_come,
            today,
        );
        Some(api::CardOwed {
            total_minor: owed.total_minor,
            closed_minor: owed.closed_minor,
            open_minor: owed.open_minor,
            to_come_minor: owed.to_come_minor,
        })
    }

    /// What tells that money paid it.
    pub fn signals(&self, today: NaiveDate) -> Result<transfer::Card, ApiError> {
        // All money in is taken as a payment, matched already or not: what is
        // found must not depend on what was found before. A refund then lowers
        // what the statement after it asks for all the same.
        let mut lines = self.instalments(&self.calendar, today).billed(&self.lines);
        for line in &mut lines {
            if line.kind == LineKind::Refund && !self.refunds.contains(&line.id) {
                line.kind = LineKind::Payment;
            }
        }
        let closed = self.calendar.terms.map_or_else(Vec::new, |terms| {
            statements(terms, &self.calendar.moves, &lines, today)
                .iter()
                .filter(|statement| statement.status != Status::Open)
                .map(|statement| transfer::Total {
                    month: statement.month,
                    closes_on: statement.closes_on,
                    total_minor: statement.total_minor,
                })
                .collect()
        });
        let first = self.lines.iter().map(|line| line.on).min();
        Ok(transfer::Card {
            pays_from: self.row.pays_from,
            payer_pct: number(self.row.payer_signal_pct)?,
            total_pct: number(self.row.total_signal_pct)?,
            closed,
            since: first.map_or(self.row.since, |first| first.min(self.row.since)),
        })
    }
}

/// The user's cards, oldest first, or only the one `only`, as of `today`.
pub(crate) async fn cards(
    db: &mut PgConnection,
    user_id: Uuid,
    only: Option<Uuid>,
    today: NaiveDate,
) -> Result<Vec<Card>, ApiError> {
    let rows: Vec<CardRow> = sqlx::query_as(
        "SELECT a.id, a.name, a.currency, a.tracked, a.closing_day, a.due_day, a.pays_from,
                a.payer_signal_pct, a.total_signal_pct,
                LEAST(a.created_at::date,
                      (SELECT min(b.reference_date) FROM balance_snapshots b
                       WHERE b.user_id = a.user_id AND b.account_id = a.id)) AS since
         FROM accounts a
         WHERE a.user_id = $1 AND a.kind = 'credit_card' AND ($2::uuid IS NULL OR a.id = $2)
         ORDER BY a.created_at, a.id",
    )
    .bind(user_id)
    .bind(only)
    .fetch_all(&mut *db)
    .await?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let mut moves: HashMap<Uuid, Moves> = HashMap::new();
    let moved: Vec<(Uuid, NaiveDate, NaiveDate)> = sqlx::query_as(
        "SELECT account_id, month, closes_on FROM statement_closings
         WHERE user_id = $1 AND account_id = ANY($2)",
    )
    .bind(user_id)
    .bind(&ids)
    .fetch_all(&mut *db)
    .await?;
    for (account, month, closes_on) in moved {
        moves.entry(account).or_default().insert(month, closes_on);
    }
    let mut said = instalments::said(db, user_id, &ids).await?;
    let found: Vec<LineRow> = sqlx::query_as(
        "SELECT t.id, t.account_id, d.counts_on, t.booked_on, t.amount_minor, t.description,
                t.counterparty_name, f.flow, x.kind AS transfer_into,
                x.tracked AS transfer_into_tracked
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id AND a.user_id = t.user_id
         CROSS JOIN LATERAL (SELECT counts_on(a.kind, t.booked_on, t.raw)) d(counts_on)
         LEFT JOIN transaction_flows f
             ON f.transaction_id = t.id AND f.user_id = t.user_id AND f.source <> 'suggestion'
         LEFT JOIN transfer_sides s
             ON s.transaction_id = t.id AND s.user_id = t.user_id AND s.review IS NULL
         LEFT JOIN accounts x ON x.id = s.to_account_id AND x.user_id = s.user_id
         WHERE t.user_id = $1 AND t.account_id = ANY($2) AND t.voided_at IS NULL
           AND d.counts_on <= $3
         UNION ALL
         SELECT p.transaction_id, p.account_id, p.booked_on, p.booked_on, p.amount_minor,
                p.description, p.counterparty_name, 'transfer', NULL, NULL
         FROM card_payments_out p
         WHERE p.user_id = $1 AND p.account_id = ANY($2) AND p.booked_on <= $3
         ORDER BY 3, 4, 1",
    )
    .bind(user_id)
    .bind(&ids)
    .bind(today)
    .fetch_all(db)
    .await?;

    let mut cards = Vec::with_capacity(rows.len());
    for row in rows {
        let closing_day = row.closing_day.map(number).transpose()?;
        let due_day = row.due_day.map(number).transpose()?;
        cards.push(Card {
            calendar: Calendar {
                terms: closing_day
                    .zip(due_day)
                    .map(|(closing_day, due_day)| Terms {
                        closing_day,
                        due_day,
                    }),
                moves: moves.remove(&row.id).unwrap_or_default(),
            },
            lines: Vec::new(),
            labels: HashMap::new(),
            purchases: Vec::new(),
            said: said.remove(&row.id).unwrap_or_default(),
            refunds: HashSet::new(),
            row,
        });
    }
    for row in found {
        let Some(card) = cards.iter_mut().find(|card| card.row.id == row.account_id) else {
            continue;
        };
        let flow = flow_of(
            "credit_card",
            row.flow.as_deref(),
            row.transfer_into.as_deref().zip(row.transfer_into_tracked),
            false,
            row.amount_minor,
        )?;
        card.lines.push(Line {
            id: row.id,
            on: row.counts_on,
            amount_minor: row.amount_minor,
            kind: LineKind::of(flow, row.amount_minor),
        });
        if row.amount_minor > 0 && row.flow.is_some() && !flow.is_internal() {
            card.refunds.insert(row.id);
        }
        card.labels.insert(
            row.id,
            Label {
                name: row
                    .counterparty_name
                    .clone()
                    .unwrap_or_else(|| row.description.clone()),
                booked_on: row.booked_on,
            },
        );
        if row.amount_minor < 0 && flow == Flow::Expense {
            card.purchases.push(Purchase {
                id: row.id,
                on: row.counts_on,
                booked_on: row.booked_on,
                amount_minor: row.amount_minor,
                description: row.description,
                counterparty: row.counterparty_name,
            });
        }
    }
    Ok(cards)
}

async fn one(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    today: NaiveDate,
) -> Result<Card, ApiError> {
    cards(db, user_id, Some(id), today)
        .await?
        .pop()
        .ok_or_else(no_card)
}

/// What the bank says the statement of `month` is, when it reports one
/// (`PRCD`). Banks differ on the sign; what is owed is above zero here.
async fn bank_total(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    all: &[Statement],
    month: NaiveDate,
) -> Result<Option<i64>, sqlx::Error> {
    let reported: Vec<(NaiveDate, i64)> = sqlx::query_as(
        "SELECT DISTINCT ON (reference_date) reference_date, amount_minor
         FROM balance_snapshots
         WHERE user_id = $1 AND account_id = $2 AND upper(balance_type) = 'PRCD'
         ORDER BY reference_date DESC, created_at DESC",
    )
    .bind(user_id)
    .bind(id)
    .fetch_all(db)
    .await?;
    Ok(reported
        .into_iter()
        .find(|(on, _)| card::reported_on(all, *on).is_some_and(|found| found.month == month))
        .map(|(_, amount_minor)| amount_minor.abs()))
}

fn summary(statement: &Statement, today: NaiveDate) -> api::Statement {
    api::Statement {
        month: statement.month,
        from: statement.from,
        closes_on: statement.closes_on,
        usually_closes_on: statement.usually_closes_on,
        due_on: statement.due_on,
        status: match statement.status {
            Status::Open => api::StatementStatus::Open,
            Status::Due => api::StatementStatus::Due,
            Status::PartlyPaid => api::StatementStatus::PartlyPaid,
            Status::Paid => api::StatementStatus::Paid,
            Status::Overdue => api::StatementStatus::Overdue,
        },
        purchases: u32::try_from(statement.purchases).unwrap_or(u32::MAX),
        purchases_minor: statement.purchases_minor,
        instalments: u32::try_from(statement.instalments).unwrap_or(u32::MAX),
        instalments_minor: statement.instalments_minor,
        refunds_minor: statement.refunds_minor,
        carried_minor: statement.carried_minor,
        total_minor: statement.total_minor,
        paid_minor: statement.paid_minor,
        left_minor: statement.left_minor(),
        rolls_over: statement.rolls_over(today),
    }
}

/// Newest first.
fn shown<'a>(
    card: &Card,
    lines: impl DoubleEndedIterator<Item = &'a Line>,
    items: &HashMap<Uuid, Uuid>,
    instalments: &Instalments,
) -> Vec<api::StatementLine> {
    let counts: HashMap<Uuid, u32> = instalments
        .plans
        .iter()
        .filter_map(|worked| Some((worked.plan?, worked.count())))
        .collect();
    lines
        .rev()
        .map(|line| {
            let label = card.labels.get(&line.id);
            api::StatementLine {
                id: line.id,
                name: label.map(|label| label.name.clone()).unwrap_or_default(),
                on: line.on,
                booked_on: label.map_or(line.on, |label| label.booked_on),
                amount_minor: line.amount_minor,
                plan_item_id: items.get(&line.id).copied(),
                instalment: match line.kind {
                    LineKind::Instalment { plan, number } => Some(InstalmentOf {
                        plan_id: plan,
                        number,
                        count: counts.get(&plan).copied().unwrap_or(number),
                    }),
                    _ => None,
                },
            }
        })
        .collect()
}

async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Today>,
) -> Result<Json<Vec<api::CardSummary>>, ApiError> {
    let today = query.day()?;
    let mut db = state.pool.acquire().await?;
    let cards = cards(&mut db, user.id, None, today).await?;
    let accounts = list_accounts(&mut db, user.id, None).await?;
    Ok(Json(
        cards
            .iter()
            .map(|card| {
                let all = card.statements(&card.calendar, today);
                let account = accounts.iter().find(|one| one.id == card.row.id);
                api::CardSummary {
                    account_id: card.row.id,
                    statement: card::in_focus(&all).map(|statement| summary(statement, today)),
                    owed: card.owed(account, &all, today),
                }
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
struct ViewQuery {
    today: Option<NaiveDate>,
    statement: Option<NaiveDate>,
}

async fn view(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    QueryParams(query): QueryParams<ViewQuery>,
) -> Result<Json<api::CardView>, ApiError> {
    let today = Today::at(query.today).day()?;
    let mut db = state.pool.acquire().await?;
    let card = one(&mut db, user.id, id, today).await?;
    let all = card.statements(&card.calendar, today);
    let statement = match query.statement {
        Some(month) => Some(find(&all, month)?),
        None => card::in_focus(&all),
    };
    let plans = card.instalments(&card.calendar, today);
    let shown = match statement {
        None => None,
        Some(statement) => {
            let ledger = load(&mut db, user.id, today, None).await?.ledger;
            let items = ledger
                .txs
                .iter()
                .filter(|tx| !ledger.instalments.contains(&tx.id))
                .filter_map(|tx| Some((tx.id, tx.plan_item?)))
                .collect();
            Some(api::StatementDetail {
                statement: summary(statement, today),
                bank_total_minor: bank_total(&mut db, user.id, id, &all, statement.month).await?,
                lines: shown(&card, statement.lines.iter(), &items, &plans),
                payments: shown(&card, statement.payments.iter(), &items, &plans),
            })
        }
    };
    let accounts = list_accounts(&mut db, user.id, Some(id)).await?;
    Ok(Json(api::CardView {
        account_id: id,
        owed: card.owed(accounts.first(), &all, today),
        shown,
        statements: all.iter().rev().map(|one| summary(one, today)).collect(),
        instalments: instalments::plans(&card, &plans),
    }))
}

fn find(all: &[Statement], month: NaiveDate) -> Result<&Statement, ApiError> {
    all.iter()
        .find(|statement| statement.month == month)
        .ok_or_else(|| ApiError::not_found("The card has no statement in that month"))
}

async fn change(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(settings): JsonBody<api::CardSettings>,
) -> Result<Json<Account>, ApiError> {
    let mut db = state.pool.begin().await?;
    transfers::lock(&mut db, user.id).await?;
    set(&mut db, user.id, id, &settings).await?;
    // Its days, what pays it and its signals say what its payments are.
    transfers::recompute(&mut db, user.id).await?;
    let account = list_accounts(&mut db, user.id, Some(id))
        .await?
        .pop()
        .ok_or_else(no_card)?;
    db.commit().await?;
    Ok(Json(account))
}

/// What the month says of the cards in its currency with something left to pay.
pub(crate) async fn signals(
    db: &mut PgConnection,
    user_id: Uuid,
    today: NaiveDate,
    currency: &str,
) -> Result<Vec<api::CardSignal>, ApiError> {
    let cards = cards(db, user_id, None, today).await?;
    Ok(cards
        .iter()
        .filter(|card| card.row.tracked && card.row.currency == currency)
        .filter_map(|card| {
            let all = card.statements(&card.calendar, today);
            let statement = card::in_focus(&all).filter(|one| one.left_minor() > 0)?;
            Some(api::CardSignal {
                account_id: card.row.id,
                name: card.row.name.clone(),
                statement: summary(statement, today),
            })
        })
        .collect())
}

/* -------------------------------------------------------- closing dates */

/// The card's closing dates with that of `month` on `closes_on`, when it may be
/// there.
fn moved(
    card: &Card,
    all: &[Statement],
    month: NaiveDate,
    closes_on: NaiveDate,
) -> Result<Calendar, ApiError> {
    let statement = find(all, month)?;
    let mut calendar = card.calendar.clone();
    calendar.moves.remove(&month);
    if closes_on == statement.usually_closes_on {
        return Ok(calendar);
    }
    let fits = calendar
        .terms
        .is_some_and(|terms| terms.may_close(&calendar.moves, month, closes_on));
    if !fits {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "closing_date_invalid",
            "A statement closes after the one before it and before the next one",
        ));
    }
    calendar.moves.insert(month, closes_on);
    Ok(calendar)
}

async fn move_closing(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam((id, month)): PathParam<(Uuid, NaiveDate)>,
    QueryParams(query): QueryParams<Today>,
    JsonBody(body): JsonBody<api::ClosingDate>,
) -> Result<StatusCode, ApiError> {
    let today = query.day()?;
    let closes_on = record::date(body.closes_on)?;
    let mut db = state.pool.begin().await?;
    transfers::lock(&mut db, user.id).await?;
    let card = one(&mut db, user.id, id, today).await?;
    let all = card.statements(&card.calendar, today);
    let then = moved(&card, &all, month, closes_on)?;
    if then.moves.contains_key(&month) {
        sqlx::query(
            "INSERT INTO statement_closings (user_id, account_id, month, closes_on)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (account_id, month) DO UPDATE SET closes_on = excluded.closes_on",
        )
        .bind(user.id)
        .bind(id)
        .bind(month)
        .bind(closes_on)
        .execute(&mut *db)
        .await?;
    } else {
        forget_move(&mut db, user.id, id, month).await?;
    }
    transfers::recompute(&mut db, user.id).await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn usual_closing(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam((id, month)): PathParam<(Uuid, NaiveDate)>,
) -> Result<StatusCode, ApiError> {
    let mut db = state.pool.begin().await?;
    transfers::lock(&mut db, user.id).await?;
    if forget_move(&mut db, user.id, id, month).await? == 0 {
        return Err(ApiError::not_found("That closing date was not moved"));
    }
    transfers::recompute(&mut db, user.id).await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn forget_move(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    month: NaiveDate,
) -> Result<u64, sqlx::Error> {
    sqlx::query(
        "DELETE FROM statement_closings WHERE user_id = $1 AND account_id = $2 AND month = $3",
    )
    .bind(user_id)
    .bind(id)
    .bind(month)
    .execute(db)
    .await
    .map(|done| done.rows_affected())
}

async fn preview(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam((id, month)): PathParam<(Uuid, NaiveDate)>,
    QueryParams(query): QueryParams<Today>,
    JsonBody(body): JsonBody<api::ClosingDate>,
) -> Result<Json<api::ClosingPreview>, ApiError> {
    let today = query.day()?;
    let mut db = state.pool.acquire().await?;
    let card = one(&mut db, user.id, id, today).await?;
    let all = card.statements(&card.calendar, today);
    let calendar = moved(&card, &all, month, record::date(body.closes_on)?)?;
    let then = card.statements(&calendar, today);
    let plans = card.instalments(&calendar, today);
    let (before, after) = (find(&all, month)?, find(&then, month)?);
    let items = HashMap::new();
    Ok(Json(api::ClosingPreview {
        before: summary(before, today),
        after: summary(after, today),
        bank_total_minor: bank_total(&mut db, user.id, id, &all, month).await?,
        joined: shown(
            &card,
            card::only_in(after, before).into_iter(),
            &items,
            &plans,
        ),
        left: shown(
            &card,
            card::only_in(before, after).into_iter(),
            &items,
            &plans,
        ),
    }))
}
