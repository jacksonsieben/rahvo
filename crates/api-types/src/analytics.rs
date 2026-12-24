//! Analytics (docs/spec/06-analytics.md): where the money went, whether
//! that is changing, and where it will land.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::month::{MonthTransaction, Period, PeriodRef};

/// Body of `GET /api/analytics/spending?from=<period>&to=<period>&account=<id>…`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct SpendingView {
    /// The day the figures are for.
    #[ts(type = "string")]
    pub today: NaiveDate,
    /// The one currency every total here is in (`EUR`).
    pub currency: String,
    /// Null while the user has no transaction and no plan item.
    pub spending: Option<Spending>,
}

/// One period, or several added up: what came in, was spent and was kept, and
/// what is behind each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Spending {
    /// The last one when several are added up.
    pub period: Period,
    /// The periods added up, oldest first; empty for a single one.
    pub added: Vec<PeriodRef>,
    /// The history starts after the period did: it is in no usual.
    pub partial: bool,
    pub previous: Option<PeriodRef>,
    pub next: Option<PeriodRef>,
    /// The last twelve, or all of this year when they are more, newest first, to
    /// pick from.
    pub periods: Vec<PeriodRef>,
    #[ts(type = "number")]
    pub came_in_minor: i64,
    #[ts(type = "number")]
    pub main_income_minor: i64,
    #[ts(type = "number")]
    pub other_income_minor: i64,
    /// Expenses, less what came back.
    #[ts(type = "number")]
    pub spent_minor: i64,
    #[ts(type = "number")]
    pub kept_minor: i64,
    /// Came in − Spent − Kept.
    #[ts(type = "number")]
    pub left_minor: i64,
    /// The usual spending: by this day of the period while it is open, of a
    /// whole one once closed. Null until enough periods have closed, and for
    /// several periods.
    #[ts(type = "number | null")]
    pub usual_minor: Option<i64>,
    /// How many more periods have to close for there to be a usual.
    pub usual_needs: u32,
    /// The top-level ones and "no category", largest first.
    pub categories: Vec<CategorySpending>,
    /// The periods of each category's `recent_minor`, oldest first; the last is
    /// this one.
    pub recent: Vec<RecentPeriod>,
    /// What came in, oldest first.
    pub income: Vec<MonthTransaction>,
    /// By the account it went to, largest first.
    pub kept: Vec<NamedAmount>,
    pub kept_transactions: Vec<MonthTransaction>,
    /// In other currencies, in no total here.
    pub left_out: Vec<LeftOut>,
}

/// A top-level category in a period, with its children.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CategorySpending {
    /// Null for the transactions that have none.
    pub category: Option<String>,
    /// In the language asked for; null for no category.
    pub name: Option<String>,
    #[ts(type = "number")]
    pub spent_minor: i64,
    #[ts(type = "number | null")]
    pub usual_minor: Option<i64>,
    /// Clearly above its usual.
    pub above_usual: bool,
    /// Below its usual by enough to say so.
    pub below_usual: bool,
    /// Its parts, largest first; empty when nothing is in a child.
    pub parts: Vec<CategoryPart>,
    /// Who most of it went to, largest first.
    pub counterparties: Vec<NamedAmount>,
    /// What went to all the others; null when there are none.
    #[ts(type = "number | null")]
    pub others_minor: Option<i64>,
    #[ts(type = "Array<number>")]
    pub recent_minor: Vec<i64>,
    /// Oldest first.
    pub transactions: Vec<MonthTransaction>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CategoryPart {
    pub category: String,
    pub name: String,
    /// The part in the category itself, in none of its children.
    pub own: bool,
    #[ts(type = "number")]
    pub spent_minor: i64,
}

/// An amount under a name; an empty one when nothing says where it went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct NamedAmount {
    pub name: String,
    #[ts(type = "number")]
    pub amount_minor: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct RecentPeriod {
    #[ts(type = "string")]
    pub start: NaiveDate,
    /// The 1st of the calendar month it is named after.
    #[ts(type = "string")]
    pub month: NaiveDate,
    pub partial: bool,
}

/// The transactions of the period in one other currency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct LeftOut {
    pub currency: String,
    #[ts(type = "number")]
    pub amount_minor: i64,
    pub transactions: Vec<MonthTransaction>,
}

/// Body of `GET /api/analytics/trends?account=<id>…`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct TrendsView {
    /// The one currency every total here is in (`EUR`).
    pub currency: String,
    /// The last twelve, oldest first; the last one is the open one, so far.
    pub periods: Vec<TrendPeriod>,
    /// What is usually spent in a whole period. Null until enough have closed.
    #[ts(type = "number | null")]
    pub usual_minor: Option<i64>,
    /// The top-level categories spent on in any of them, and "no category",
    /// largest first.
    pub categories: Vec<TrendCategory>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct TrendPeriod {
    #[ts(type = "string")]
    pub start: NaiveDate,
    /// The 1st of the calendar month it is named after.
    #[ts(type = "string")]
    pub month: NaiveDate,
    /// The history starts after the period did: it is in no usual.
    pub partial: bool,
    pub open: bool,
    pub lines: Lines,
}

/// The four lines: Left is Came in − Spent − Kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Lines {
    #[ts(type = "number")]
    pub came_in_minor: i64,
    #[ts(type = "number")]
    pub spent_minor: i64,
    #[ts(type = "number")]
    pub kept_minor: i64,
    #[ts(type = "number")]
    pub left_minor: i64,
}

/// A category in each period of the trend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct TrendCategory {
    /// Null for the transactions that have none.
    pub category: Option<String>,
    /// In the language asked for; null for no category.
    pub name: Option<String>,
    pub periods: Vec<TrendAmount>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct TrendAmount {
    #[ts(type = "number")]
    pub spent_minor: i64,
    /// Clearly above what was usual for it then.
    pub above_usual: bool,
}

/// Body of `GET /api/analytics/projection`: an estimate, over every account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ProjectionView {
    /// The one currency every total here is in (`EUR`).
    pub currency: String,
    /// Null while the user has no transaction and no plan item.
    pub projection: Option<Projection>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Projection {
    /// The open one.
    pub period: Period,
    /// The first day of a period with a projection.
    pub from_day: u32,
    /// Null before that day.
    pub close: Option<ProjectedClose>,
    pub year: YearProjection,
}

/// Where the unplanned spending still to come is taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
#[serde(rename_all = "snake_case")]
pub enum ProjectionMethod {
    /// What is usual from this day to the end of a period.
    Usual,
    /// The pace of this period, until enough have closed: rough.
    Pace,
    /// The salary has not arrived: nothing after today is assumed.
    NoEndDate,
}

/// The open period at close. Spending is positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ProjectedClose {
    pub method: ProjectionMethod,
    #[ts(type = "number")]
    pub spent_so_far_minor: i64,
    #[ts(type = "number")]
    pub fixed_to_come_minor: i64,
    /// What is left in the envelopes.
    #[ts(type = "number")]
    pub variable_to_come_minor: i64,
    #[ts(type = "number")]
    pub unplanned_so_far_minor: i64,
    #[ts(type = "number")]
    pub unplanned_to_come_minor: i64,
    /// Spent so far and all that is to come.
    #[ts(type = "number")]
    pub spent_minor: i64,
    /// Goes to Kept, not to Spent.
    #[ts(type = "number")]
    pub saving_to_come_minor: i64,
    /// The month's Free now.
    #[ts(type = "number")]
    pub free_now_minor: i64,
    /// Free now less the unplanned still to come.
    #[ts(type = "number")]
    pub free_minor: i64,
}

/// The periods named after the months of the open one's year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct YearProjection {
    pub year: i32,
    /// The first day of its first period.
    #[ts(type = "string")]
    pub start: NaiveDate,
    /// The last day of its last one, as expected.
    #[ts(type = "string")]
    pub end: NaiveDate,
    /// How many have started, with the open one.
    pub started: u32,
    /// How many are still to start.
    pub to_come: u32,
    pub so_far: Lines,
    /// The whole year. Null when the open period has no projection, or when no
    /// main income says what the periods to come bring in.
    pub projected: Option<Lines>,
    /// The part of it in the periods still to start.
    pub projected_to_come: Option<Lines>,
}
