//! Analytics (docs/spec/06-analytics.md). The rules are in
//! `rahvo_domain::month::spending`; this reads what they need and names it.
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/analytics/spending` | where the money of a period went |
//!
//! `?from=` is any day of the period, the open one without it; `?account=`,
//! once per account, looks at those only; `?language=` is the one the built-in
//! categories are named in, and `?today=` as in the month.

use std::collections::{BTreeMap, HashSet};

use api_types::analytics as api;
use api_types::month::PeriodRef;
use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use chrono::{NaiveDate, Utc};
use rahvo_domain::{
    category::{Categories, CategoryId, Language},
    month::{
        Tx,
        period::Period,
        spending::{Analysis, CategorySpending, TOP_COUNTERPARTIES, by_name, counts, kept_minor},
    },
    record,
};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    json::QueryParams,
    month::{
        load::{Loaded, load},
        no_period, view,
    },
};

/// How many periods there are to pick from.
const PICKABLE: usize = 12;

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route("/api/analytics/spending", get(spending))
}

#[derive(Default)]
struct Asked {
    from: Option<NaiveDate>,
    today: Option<NaiveDate>,
    language: Language,
    /// Empty for all of them.
    accounts: HashSet<Uuid>,
}

/// By hand, as `account` comes once per account.
impl TryFrom<Vec<(String, String)>> for Asked {
    type Error = ApiError;

    fn try_from(query: Vec<(String, String)>) -> Result<Self, ApiError> {
        let wrong = |name: &str| {
            let message = format!("`{name}` is not valid");
            ApiError::new(StatusCode::BAD_REQUEST, "bad_request", message)
        };
        let mut asked = Self::default();
        for (name, value) in query {
            let day = || value.parse().map_err(|_| wrong(&name));
            match name.as_str() {
                "from" => asked.from = Some(day()?),
                "today" => asked.today = Some(day()?),
                "language" => asked.language = Language::of(&value),
                "account" => {
                    asked
                        .accounts
                        .insert(value.parse().map_err(|_| wrong(&name))?);
                }
                _ => {}
            }
        }
        Ok(asked)
    }
}

async fn spending(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Vec<(String, String)>>,
) -> Result<Json<api::SpendingView>, ApiError> {
    let asked = Asked::try_from(query)?;
    let today = record::date(asked.today.unwrap_or_else(|| Utc::now().date_naive()))?;
    let mut db = state.pool.acquire().await?;
    if !asked.accounts.is_empty() {
        check_accounts(&mut db, user.id, &asked.accounts).await?;
    }
    let loaded = load(&mut db, user.id, today, None).await?;
    Ok(Json(api::SpendingView {
        today,
        currency: loaded.currency.clone(),
        spending: view_of(&loaded, &asked)?,
    }))
}

async fn check_accounts(
    db: &mut PgConnection,
    user_id: Uuid,
    accounts: &HashSet<Uuid>,
) -> Result<(), ApiError> {
    let ids: Vec<Uuid> = accounts.iter().copied().collect();
    let known: i64 =
        sqlx::query_scalar("SELECT count(*) FROM accounts WHERE user_id = $1 AND id = ANY($2)")
            .bind(user_id)
            .bind(&ids)
            .fetch_one(db)
            .await?;
    if usize::try_from(known) == Ok(ids.len()) {
        Ok(())
    } else {
        Err(ApiError::not_found("No such account"))
    }
}

/// The period holding `asked.from`, or the open one.
fn view_of(loaded: &Loaded, asked: &Asked) -> Result<Option<api::Spending>, ApiError> {
    let looked_at = |tx: &Tx| {
        asked.accounts.is_empty()
            || loaded
                .labels
                .get(&tx.id)
                .is_some_and(|label| asked.accounts.contains(&label.counts_on))
    };
    let analysis = Analysis::new(&loaded.ledger, looked_at);
    let periods = &analysis.periods;
    let index = match asked.from {
        _ if periods.is_empty() => return Ok(None),
        None => periods.len() - 1,
        Some(day) => periods
            .iter()
            .position(|period| period.contains(day))
            .ok_or_else(no_period)?,
    };
    let period = &periods[index];
    let found = analysis.spending(index);

    let arrivals = loaded.arrivals();
    let transactions = |ids: &[Uuid]| view::transactions(loaded, &arrivals, ids);
    let period_ref = |period: &Period| PeriodRef {
        start: period.start,
        month: period.month,
    };
    Ok(Some(api::Spending {
        period: view::period(loaded, period),
        partial: analysis.is_partial(period),
        previous: index.checked_sub(1).map(|at| period_ref(&periods[at])),
        next: periods.get(index + 1).map(period_ref),
        periods: periods
            .iter()
            .rev()
            .take(PICKABLE)
            .map(period_ref)
            .collect(),
        came_in_minor: found.came_in_minor(),
        main_income_minor: found.main_income_minor,
        other_income_minor: found.other_income_minor,
        spent_minor: found.spent_minor,
        kept_minor: found.kept_minor,
        left_minor: found.left_minor(),
        usual_minor: found.usual_minor,
        usual_needs: view::count(found.usual_needs),
        categories: found
            .categories
            .iter()
            .map(|category| category_view(loaded, asked.language, category, &transactions))
            .collect(),
        recent: analysis
            .recent(index)
            .map(|at| &periods[at])
            .map(|recent| api::RecentPeriod {
                start: recent.start,
                month: recent.month,
                partial: analysis.is_partial(recent),
            })
            .collect(),
        income: transactions(&found.income),
        kept: kept(loaded, period, &found.kept),
        kept_transactions: kept_transactions(loaded, transactions(&found.kept)),
        left_out: left_out(loaded, period, looked_at),
    }))
}

fn category_view(
    loaded: &Loaded,
    language: Language,
    found: &CategorySpending,
    transactions: &impl Fn(&[Uuid]) -> Vec<api_types::month::MonthTransaction>,
) -> api::CategorySpending {
    let categories = &loaded.ledger.categories;
    let transactions = transactions(&found.transactions);
    let mut counterparties = named(by_name(
        transactions
            .iter()
            .map(|tx| (tx.name.clone(), -tx.amount_minor)),
    ));
    let others = counterparties.split_off(counterparties.len().min(TOP_COUNTERPARTIES));
    api::CategorySpending {
        category: found.category.map(|id| id.to_string()),
        name: found.category.map(|id| name_of(categories, id, language)),
        spent_minor: found.spent_minor,
        usual_minor: found.usual_minor,
        above_usual: found.above_usual,
        parts: found
            .parts
            .iter()
            .map(|(id, spent_minor)| api::CategoryPart {
                category: id.to_string(),
                name: name_of(categories, *id, language),
                own: Some(*id) == found.category,
                spent_minor: *spent_minor,
            })
            .collect(),
        others_minor: (!others.is_empty())
            .then(|| others.iter().map(|other| other.amount_minor).sum()),
        counterparties,
        recent_minor: found.recent_minor.clone(),
        transactions,
    }
}

fn name_of(categories: &Categories, id: CategoryId, language: Language) -> String {
    categories.name(id, language).unwrap_or_default().to_owned()
}

fn named(amounts: Vec<(String, i64)>) -> Vec<api::NamedAmount> {
    amounts
        .into_iter()
        .map(|(name, amount_minor)| api::NamedAmount { name, amount_minor })
        .collect()
}

/// What was kept, by the account it went to, less what was taken out of it; a saving whose other side isn't
/// known goes by its plan item.
fn kept(loaded: &Loaded, period: &Period, ids: &[Uuid]) -> Vec<api::NamedAmount> {
    let ledger = &loaded.ledger;
    named(by_name(
        ledger
            .txs
            .iter()
            .filter(|tx| ids.contains(&tx.id))
            .map(|tx| {
                let account = loaded
                    .labels
                    .get(&tx.id)
                    .and_then(|label| label.kept_in.clone());
                let item = || {
                    let item = ledger
                        .plan
                        .iter()
                        .find(|item| Some(item.id) == tx.plan_item)?;
                    Some(item.in_period(period)?.name.clone())
                };
                (account.or_else(item).unwrap_or_default(), kept_minor(tx))
            }),
    ))
}

/// Money taken out of savings is shown as what came back, whichever side says so.
fn kept_transactions(
    loaded: &Loaded,
    mut transactions: Vec<api_types::month::MonthTransaction>,
) -> Vec<api_types::month::MonthTransaction> {
    let taken: HashSet<Uuid> = loaded
        .ledger
        .txs
        .iter()
        .filter(|tx| tx.taken_from_savings)
        .map(|tx| tx.id)
        .collect();
    for tx in &mut transactions {
        if taken.contains(&tx.id) {
            tx.amount_minor = tx.amount_minor.abs();
        }
    }
    transactions
}

fn left_out(
    loaded: &Loaded,
    period: &Period,
    looked_at: impl Fn(&Tx) -> bool,
) -> Vec<api::LeftOut> {
    let mut by_currency: BTreeMap<&str, Vec<&Tx>> = BTreeMap::new();
    for (currency, tx) in &loaded.other_currencies {
        if period.contains(tx.booked_on) && counts(tx) && looked_at(tx) {
            by_currency.entry(currency).or_default().push(tx);
        }
    }
    by_currency
        .into_iter()
        .map(|(currency, txs)| api::LeftOut {
            currency: currency.to_owned(),
            amount_minor: txs.iter().map(|tx| tx.amount_minor).sum(),
            transactions: txs
                .into_iter()
                .map(|tx| view::transaction(loaded, tx, false))
                .collect(),
        })
        .collect()
}
