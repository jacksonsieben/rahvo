//! Analytics (docs/spec/06-analytics.md): where the money of a period went.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::month::{MonthTransaction, Period, PeriodRef};

/// Body of `GET /api/analytics/spending?from=<period>&account=<id>…`.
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

/// One period: what came in, was spent and was kept, and what is behind each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Spending {
    pub period: Period,
    /// The history starts after the period did: it is in no usual.
    pub partial: bool,
    pub previous: Option<PeriodRef>,
    pub next: Option<PeriodRef>,
    /// The last twelve, newest first, to pick one from.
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
    /// whole one once closed. Null until enough periods have closed.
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
