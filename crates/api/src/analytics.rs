//! Analytics (docs/spec/06-analytics.md). The rules are in
//! `rahvo_domain::month::spending` and `projection`; this reads what they need and names it.
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/analytics/spending` | where the money of a period went, or of several |
//! | `GET /api/analytics/trends` | the last twelve periods, and what is usual |
//! | `GET /api/analytics/projection` | the open period at close, and its year |
//!
//! `?from=` is any day of the period, the open one without it; with `?to=`, the
//! periods from the one to the other are added up. `?account=`, once per account,
//! looks at those only (the projection has the plan in it, which belongs to no
//! account). `?language=` is the one the built-in categories are named in, and
//! `?today=` as in the month.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashSet},
    ops::RangeInclusive,
};

use api_types::analytics as api;
use api_types::month::PeriodRef;
use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use chrono::{Datelike, NaiveDate, Utc};
use rahvo_domain::{
    category::{Categories, CategoryId, Language},
    month::{
        Tx,
        period::Period,
        projection::{Close, FROM_DAY, Method, Year},
        spending::{
            Analysis, CategorySpending, Lines, TOP_COUNTERPARTIES, by_name, counts, kept_minor,
        },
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
    Router::new()
        .route("/api/analytics/spending", get(spending))
        .route("/api/analytics/trends", get(trends))
        .route("/api/analytics/projection", get(projection))
}

#[derive(Default)]
struct Asked {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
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
                "to" => asked.to = Some(day()?),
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
    let loaded = load_for(&state, user.id, &asked).await?;
    Ok(Json(api::SpendingView {
        today: loaded.ledger.today,
        currency: loaded.currency.clone(),
        spending: view_of(&loaded, &asked)?,
    }))
}

async fn trends(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Vec<(String, String)>>,
) -> Result<Json<api::TrendsView>, ApiError> {
    let asked = Asked::try_from(query)?;
    let loaded = load_for(&state, user.id, &asked).await?;
    let analysis = Analysis::new(&loaded.ledger, |tx| asked.looks_at(&loaded, tx));
    Ok(Json(trends_view(&loaded, &analysis, asked.language)))
}

async fn projection(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Vec<(String, String)>>,
) -> Result<Json<api::ProjectionView>, ApiError> {
    let asked = Asked::try_from(query)?;
    let loaded = load_for(&state, user.id, &asked).await?;
    let analysis = Analysis::new(&loaded.ledger, |_| true);
    let found = analysis.periods.last().zip(analysis.projection());
    Ok(Json(api::ProjectionView {
        currency: loaded.currency.clone(),
        projection: found.map(|(open, projection)| api::Projection {
            period: view::period(&loaded, open),
            from_day: u32::try_from(FROM_DAY).unwrap_or_default(),
            close: projection.close.map(close_view),
            year: year_view(&projection.year),
        }),
    }))
}

/// The ledger as of the day asked for, once the accounts are known to be theirs.
async fn load_for(state: &AppState, user_id: Uuid, asked: &Asked) -> Result<Loaded, ApiError> {
    let today = record::date(asked.today.unwrap_or_else(|| Utc::now().date_naive()))?;
    let mut db = state.pool.acquire().await?;
    if !asked.accounts.is_empty() {
        check_accounts(&mut db, user_id, &asked.accounts).await?;
    }
    load(&mut db, user_id, today, None).await
}

impl Asked {
    fn looks_at(&self, loaded: &Loaded, tx: &Tx) -> bool {
        self.accounts.is_empty()
            || loaded
                .labels
                .get(&tx.id)
                .is_some_and(|label| self.accounts.contains(&label.counts_on))
    }

    /// The indices of the periods asked for: the one holding `from`, or the open
    /// one; up to the one holding `to`.
    fn range(&self, periods: &[Period]) -> Result<RangeInclusive<usize>, ApiError> {
        let holding = |day: Option<NaiveDate>| match day {
            None => periods.len().checked_sub(1),
            Some(day) => periods.iter().position(|period| period.contains(day)),
        };
        let first = holding(self.from).ok_or_else(no_period)?;
        let last = match self.to {
            None => first,
            Some(_) => holding(self.to).ok_or_else(no_period)?,
        };
        if last < first {
            let message = "`to` is before `from`";
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                "bad_request",
                message,
            ));
        }
        Ok(first..=last)
    }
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

fn view_of(loaded: &Loaded, asked: &Asked) -> Result<Option<api::Spending>, ApiError> {
    let looked_at = |tx: &Tx| asked.looks_at(loaded, tx);
    let analysis = Analysis::new(&loaded.ledger, looked_at);
    let periods = &analysis.periods;
    let Some(open) = periods.last() else {
        return Ok(None);
    };
    let range = asked.range(periods)?;
    let index = *range.end();
    let period = &periods[index];
    let these = &periods[range.clone()];
    let several = asked.to.is_some();
    let found = if several {
        analysis.added_up(range)
    } else {
        analysis.spending(index)
    };
    let this_year = periods
        .iter()
        .filter(|period| period.month.year() == open.month.year())
        .count();

    let arrivals = loaded.arrivals();
    let transactions = |ids: &[Uuid]| view::transactions(loaded, &arrivals, ids);
    Ok(Some(api::Spending {
        period: view::period(loaded, period),
        added: if several {
            these.iter().map(period_ref).collect()
        } else {
            Vec::new()
        },
        partial: analysis.is_partial(period),
        previous: index
            .checked_sub(1)
            .filter(|_| !several)
            .map(|at| period_ref(&periods[at])),
        next: periods.get(index + 1).filter(|_| !several).map(period_ref),
        periods: periods
            .iter()
            .rev()
            .take(PICKABLE.max(this_year))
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
        kept: kept(loaded, these, &found.kept),
        kept_transactions: kept_transactions(loaded, transactions(&found.kept)),
        left_out: left_out(loaded, these, looked_at),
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
        below_usual: found.below_usual,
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
fn kept(loaded: &Loaded, periods: &[Period], ids: &[Uuid]) -> Vec<api::NamedAmount> {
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
                    let period = periods.iter().find(|one| one.contains(tx.booked_on))?;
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
    periods: &[Period],
    looked_at: impl Fn(&Tx) -> bool,
) -> Vec<api::LeftOut> {
    let mut by_currency: BTreeMap<&str, Vec<&Tx>> = BTreeMap::new();
    for (currency, tx) in &loaded.other_currencies {
        let inside = periods.iter().any(|one| one.contains(tx.booked_on));
        if inside && counts(tx) && looked_at(tx) {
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

fn period_ref(period: &Period) -> PeriodRef {
    PeriodRef {
        start: period.start,
        month: period.month,
    }
}

fn lines_view(lines: Lines) -> api::Lines {
    api::Lines {
        came_in_minor: lines.came_in_minor,
        spent_minor: lines.spent_minor,
        kept_minor: lines.kept_minor,
        left_minor: lines.left_minor(),
    }
}

fn trends_view(loaded: &Loaded, analysis: &Analysis, language: Language) -> api::TrendsView {
    let known = &loaded.ledger.categories;
    let trend = analysis.trend();
    let mut categories: Vec<api::TrendCategory> = known
        .ids()
        .map(Some)
        .chain([None])
        .filter_map(|id| {
            let periods: Vec<api::TrendAmount> = trend
                .iter()
                .map(|period| {
                    let found = period.categories.iter().find(|(one, ..)| *one == id);
                    let (spent_minor, above_usual) =
                        found.map_or((0, false), |(_, minor, above)| (*minor, *above));
                    api::TrendAmount {
                        spent_minor,
                        above_usual,
                    }
                })
                .collect();
            let some = id.is_none() || periods.iter().any(|one| one.spent_minor != 0);
            some.then(|| api::TrendCategory {
                category: id.map(|id| id.to_string()),
                name: id.map(|id| name_of(known, id, language)),
                periods,
            })
        })
        .collect();
    categories.sort_by_key(|category| {
        let total: i64 = category.periods.iter().map(|one| one.spent_minor).sum();
        Reverse(total)
    });
    api::TrendsView {
        currency: loaded.currency.clone(),
        usual_minor: analysis.usual_whole(),
        periods: trend
            .iter()
            .map(|found| {
                let period = &analysis.periods[found.index];
                api::TrendPeriod {
                    start: period.start,
                    month: period.month,
                    partial: analysis.is_partial(period),
                    open: !period.is_closed(),
                    lines: lines_view(found.lines),
                }
            })
            .collect(),
        categories,
    }
}

fn close_view(close: Close) -> api::ProjectedClose {
    api::ProjectedClose {
        method: match close.method {
            Method::Usual => api::ProjectionMethod::Usual,
            Method::Pace => api::ProjectionMethod::Pace,
            Method::NoEndDate => api::ProjectionMethod::NoEndDate,
        },
        spent_so_far_minor: close.spent_so_far_minor,
        fixed_to_come_minor: close.fixed_to_come_minor,
        variable_to_come_minor: close.variable_to_come_minor,
        unplanned_so_far_minor: close.unplanned_so_far_minor,
        unplanned_to_come_minor: close.unplanned_to_come_minor,
        spent_minor: close.spent_minor,
        saving_to_come_minor: close.saving_to_come_minor,
        free_now_minor: close.free_now_minor,
        free_minor: close.free_minor,
    }
}

fn year_view(year: &Year) -> api::YearProjection {
    api::YearProjection {
        year: year.year,
        start: year.start,
        end: year.end,
        started: view::count(year.started),
        to_come: view::count(year.to_come),
        so_far: lines_view(year.so_far),
        projected: year.projected.map(|found| lines_view(found.lines)),
        projected_to_come: year.projected.map(|found| lines_view(found.to_come)),
    }
}
