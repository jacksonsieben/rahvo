//! Where a period's money went (spec 06, "Where the money goes"): what came in,
//! what was spent by category, what was kept, and what is usual.
//!
//! Several periods add up, and each is compared with the ones before it.
//!
//! It counts the same transactions as the cascade, on the same side: a test
//! holds the two together.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::ops::RangeInclusive;

use chrono::{Days, NaiveDate};
use uuid::Uuid;

use super::period::Period;
use super::plan::PlanItemType;
use super::salary::RECENT;
use super::signals::{USUAL_NEEDS, clearly_above};
use super::{Ledger, Tx, median};
use crate::category::{CategoryId, CategoryKind};
use crate::flow::Flow;

/// How many counterparties of a category are named; the rest are "others".
pub const TOP_COUNTERPARTIES: usize = 5;

/// How many periods the trend goes back, with the open one.
pub const TREND: usize = 12;
/// Less than this below its usual, in minor units, is not worth a line.
pub const BELOW_MIN_MINOR: i64 = 1_000;

/// One period, or several added up. Amounts are in minor units, and spending is positive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spending {
    pub main_income_minor: i64,
    pub other_income_minor: i64,
    /// Expenses, less what came back.
    pub spent_minor: i64,
    /// Savings, less what was taken out of them.
    pub kept_minor: i64,
    /// The usual spending: by this day of the period while it is open, of a
    /// whole period once closed. `None` until enough periods have closed, and
    /// for several periods: a sum has no usual.
    pub usual_minor: Option<i64>,
    /// How many more periods have to close for there to be a usual.
    pub usual_needs: usize,
    /// The top-level ones and "no category", largest first.
    pub categories: Vec<CategorySpending>,
    /// What came in and what was kept, oldest first.
    pub income: Vec<Uuid>,
    pub kept: Vec<Uuid>,
}

impl Spending {
    pub fn came_in_minor(&self) -> i64 {
        self.main_income_minor + self.other_income_minor
    }

    pub fn lines(&self) -> Lines {
        Lines {
            came_in_minor: self.came_in_minor(),
            spent_minor: self.spent_minor,
            kept_minor: self.kept_minor,
        }
    }

    /// What the period added to the accounts, or took from them.
    pub fn left_minor(&self) -> i64 {
        self.lines().left_minor()
    }
}

/// A top-level category, with its children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategorySpending {
    /// `None` is "no category".
    pub category: Option<CategoryId>,
    pub spent_minor: i64,
    pub usual_minor: Option<i64>,
    /// Clearly above its usual, by the thresholds of the month's signal.
    pub above_usual: bool,
    /// Below its usual by enough to say so.
    pub below_usual: bool,
    /// Its parts, largest first; its own id is what is in none of its children.
    /// Empty when nothing is in a child.
    pub parts: Vec<(CategoryId, i64)>,
    /// The same category in each of [`Analysis::recent`].
    pub recent_minor: Vec<i64>,
    /// Oldest first.
    pub transactions: Vec<Uuid>,
}

/// One period of the trend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrendPeriod {
    /// Its index in [`Analysis::periods`].
    pub index: usize,
    pub lines: Lines,
    /// What each top-level category amounts to, and whether it is clearly above
    /// what was usual for it then.
    pub categories: Vec<(Option<CategoryId>, i64, bool)>,
}

/// The four lines of a period, or of several added up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Lines {
    pub came_in_minor: i64,
    pub spent_minor: i64,
    pub kept_minor: i64,
}

impl Lines {
    pub fn left_minor(&self) -> i64 {
        self.came_in_minor - self.spent_minor - self.kept_minor
    }
}

impl std::ops::Add for Lines {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            came_in_minor: self.came_in_minor + other.came_in_minor,
            spent_minor: self.spent_minor + other.spent_minor,
            kept_minor: self.kept_minor + other.kept_minor,
        }
    }
}

impl std::iter::Sum for Lines {
    fn sum<I: Iterator<Item = Self>>(all: I) -> Self {
        all.fold(Self::default(), std::ops::Add::add)
    }
}

/// What each top-level category amounts to.
type ByCategory = HashMap<Option<CategoryId>, i64>;

/// The line of a period a transaction counts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    CameIn,
    Spent,
    Kept,
}

/// The periods of a ledger, and the transactions to look at in them: all of
/// them, or those of the accounts the user chose.
pub struct Analysis<'a> {
    pub(super) ledger: &'a Ledger,
    /// Oldest first, as in [`Ledger::periods`].
    pub periods: Vec<Period>,
    txs: Vec<&'a Tx>,
    /// The day of the first transaction looked at.
    history_start: Option<NaiveDate>,
}

impl<'a> Analysis<'a> {
    pub fn new(ledger: &'a Ledger, looked_at: impl Fn(&Tx) -> bool) -> Self {
        let mut txs: Vec<&Tx> = ledger
            .booked_by(ledger.today)
            .filter(|tx| looked_at(tx))
            .collect();
        txs.sort_by_key(|tx| (tx.booked_on, tx.id));
        Self {
            ledger,
            periods: ledger.periods(),
            history_start: txs.first().map(|tx| tx.booked_on),
            txs,
        }
    }

    /// Whether the history starts after the period did, so that part of it is
    /// not known. It is shown, and is in no usual.
    pub fn is_partial(&self, period: &Period) -> bool {
        self.history_start.is_none_or(|first| period.start < first)
    }

    /// The indices of the last periods up to `index`, oldest first.
    pub fn recent(&self, index: usize) -> RangeInclusive<usize> {
        (index + 1).saturating_sub(RECENT)..=index
    }

    /// Where the money of the period at `index` went.
    pub fn spending(&self, index: usize) -> Spending {
        self.work_out(index..=index, &self.usual_periods(index))
    }

    /// Where the money of several periods went, added up. A sum has no usual.
    pub fn added_up(&self, range: RangeInclusive<usize>) -> Spending {
        Spending {
            usual_needs: 0,
            ..self.work_out(range, &[])
        }
    }

    /// The last periods, oldest first; the last one is the open one.
    pub fn trend(&self) -> Vec<TrendPeriod> {
        (self.periods.len().saturating_sub(TREND)..self.periods.len())
            .map(|index| {
                let spending = self.spending(index);
                TrendPeriod {
                    index,
                    lines: spending.lines(),
                    categories: spending
                        .categories
                        .iter()
                        .map(|one| (one.category, one.spent_minor, one.above_usual))
                        .collect(),
                }
            })
            .collect()
    }

    /// What is usually spent in a whole period, as of the open one.
    pub fn usual_whole(&self) -> Option<i64> {
        let spent: Vec<i64> = self
            .baseline(self.periods.len().checked_sub(1)?)
            .map(|period| self.by_category(period, period.end).values().sum())
            .collect();
        usual_of(&spent)
    }

    /// The four lines of the period at `index`.
    pub fn lines_of(&self, index: usize) -> Lines {
        let mut lines = Lines::default();
        for (tx, line) in self.lines(&self.periods[index], self.ledger.today) {
            match line {
                Line::CameIn => lines.came_in_minor += tx.amount_minor,
                Line::Spent => lines.spent_minor -= tx.amount_minor,
                Line::Kept => lines.kept_minor += kept_minor(tx),
            }
        }
        lines
    }

    fn work_out(&self, range: RangeInclusive<usize>, usual: &[ByCategory]) -> Spending {
        let last = *range.end();
        let arrivals: Vec<Uuid> = match &self.ledger.main_income {
            Some(source) => source.arrivals(&self.ledger.txs),
            None => Vec::new(),
        }
        .iter()
        .map(|tx| tx.id)
        .collect();

        let mut spending = Spending {
            main_income_minor: 0,
            other_income_minor: 0,
            spent_minor: 0,
            kept_minor: 0,
            usual_minor: None,
            usual_needs: 0,
            categories: Vec::new(),
            income: Vec::new(),
            kept: Vec::new(),
        };
        // "No category" is there even with nothing in it.
        let mut found: HashMap<Option<CategoryId>, CategorySpending> =
            HashMap::from([(None, empty(None))]);
        let mut parts: HashMap<CategoryId, i64> = HashMap::new();
        let counted = self.periods[range]
            .iter()
            .flat_map(|period| self.lines(period, self.ledger.today));
        for (tx, line) in counted {
            match line {
                Line::CameIn => {
                    if arrivals.contains(&tx.id) {
                        spending.main_income_minor += tx.amount_minor;
                    } else {
                        spending.other_income_minor += tx.amount_minor;
                    }
                    spending.income.push(tx.id);
                }
                Line::Kept => {
                    spending.kept_minor += kept_minor(tx);
                    spending.kept.push(tx.id);
                }
                Line::Spent => {
                    spending.spent_minor -= tx.amount_minor;
                    let category = self.category(tx);
                    let top = category.map(|id| self.top_level(id));
                    let entry = found.entry(top).or_insert_with(|| empty(top));
                    entry.spent_minor -= tx.amount_minor;
                    entry.transactions.push(tx.id);
                    if let Some(id) = category {
                        *parts.entry(id).or_default() -= tx.amount_minor;
                    }
                }
            }
        }

        let recent: Vec<_> = self
            .recent(last)
            .map(|at| self.by_category(&self.periods[at], self.ledger.today))
            .collect();
        spending.usual_needs = USUAL_NEEDS.saturating_sub(usual.len());
        let median_of =
            |of: &dyn Fn(&ByCategory) -> i64| usual_of(&usual.iter().map(of).collect::<Vec<i64>>());
        spending.usual_minor = median_of(&|period| period.values().sum());

        // In the order the categories are kept, which settles a tie.
        let order = self.ledger.categories.ids().map(Some).chain([None]);
        for id in order {
            let Some(mut category) = found.remove(&id) else {
                continue;
            };
            let amount = |period: &ByCategory| period.get(&id).copied().unwrap_or(0);
            category.usual_minor = median_of(&amount);
            category.above_usual = category
                .usual_minor
                .is_some_and(|usual| clearly_above(category.spent_minor, usual));
            category.below_usual = category.usual_minor.is_some_and(|usual| {
                id.is_some()
                    && category.spent_minor > 0
                    && usual - category.spent_minor >= BELOW_MIN_MINOR
            });
            category.recent_minor = recent.iter().map(amount).collect();
            category.parts = parts
                .iter()
                .filter(|(part, _)| Some(self.top_level(**part)) == id)
                .map(|(part, minor)| (*part, *minor))
                .collect();
            if category.parts.iter().all(|(part, _)| Some(*part) == id) {
                category.parts.clear();
            }
            category
                .parts
                .sort_by_key(|(part, minor)| (Reverse(*minor), part.to_string()));
            spending.categories.push(category);
        }
        spending
            .categories
            .sort_by_key(|category| Reverse(category.spent_minor));
        spending
    }

    /// What each top-level category amounted to in the last closed periods
    /// before the one at `index`: whole, or up to the day it is in now.
    fn usual_periods(&self, index: usize) -> Vec<ByCategory> {
        let period = &self.periods[index];
        let into = (!period.is_closed())
            .then(|| u64::try_from(period.day_number(self.ledger.today) - 1).unwrap_or(0));
        self.baseline(index)
            .map(|before| {
                let until = match into {
                    Some(days) => before.start + Days::new(days),
                    None => before.end,
                };
                self.by_category(before, until)
            })
            .collect()
    }

    /// The closed periods before the one at `index` that say what is usual: the
    /// last six, without the partial one. Newest first.
    pub(super) fn baseline(&self, index: usize) -> impl Iterator<Item = &Period> {
        self.periods[..index]
            .iter()
            .rev()
            .filter(|before| before.is_closed() && !self.is_partial(before))
            .take(RECENT)
    }

    fn by_category(&self, period: &Period, until: NaiveDate) -> ByCategory {
        let mut totals = ByCategory::new();
        for (tx, line) in self.lines(period, until) {
            if line == Line::Spent {
                let top = self.category(tx).map(|id| self.top_level(id));
                *totals.entry(top).or_default() -= tx.amount_minor;
            }
        }
        totals
    }

    /// The transactions of `period` booked by `until` that count, and where.
    fn lines(&self, period: &Period, until: NaiveDate) -> Vec<(&'a Tx, Line)> {
        let plan: HashMap<Uuid, PlanItemType> = self
            .ledger
            .plan
            .iter()
            .filter(|item| item.in_period(period).is_some())
            .map(|item| (item.id, item.kind))
            .collect();
        self.txs
            .iter()
            .filter(|tx| tx.booked_on <= until && period.contains(tx.booked_on))
            .filter_map(|tx| {
                let item = tx.plan_item.and_then(|id| plan.get(&id).copied());
                Some((*tx, line_of(tx, item)?))
            })
            .collect()
    }

    /// The category an expense counts in. Money back on a plan item comes as
    /// income, and a category of income says nothing about spending.
    fn category(&self, tx: &Tx) -> Option<CategoryId> {
        tx.category
            .filter(|id| self.ledger.categories.kind(*id) == Some(CategoryKind::Expense))
    }

    fn top_level(&self, id: CategoryId) -> CategoryId {
        self.ledger.categories.parent(id).unwrap_or(id)
    }
}

/// The median, once there are enough periods to call it usual.
pub(super) fn usual_of(values: &[i64]) -> Option<i64> {
    (values.len() >= USUAL_NEEDS)
        .then(|| median(values))
        .flatten()
}

fn empty(category: Option<CategoryId>) -> CategorySpending {
    CategorySpending {
        category,
        spent_minor: 0,
        usual_minor: None,
        above_usual: false,
        below_usual: false,
        parts: Vec::new(),
        recent_minor: Vec::new(),
        transactions: Vec::new(),
    }
}

/// Whether a transaction counts when looking at where the money went, whatever
/// plan item it is linked to: one in another currency is only listed. Money taken
/// out of savings may have its other side among those counted, so it is not.
pub fn counts(tx: &Tx) -> bool {
    !tx.taken_from_savings && line_of(tx, None).is_some()
}

/// What a transaction of the kept line adds to it. Money taken out of savings
/// lowers it, whichever side says so.
pub fn kept_minor(tx: &Tx) -> i64 {
    if tx.taken_from_savings {
        -tx.amount_minor.abs()
    } else {
        -tx.amount_minor
    }
}

/// As the cascade counts it: what is linked to a plan item is a payment of it or
/// money back on it, and a saving counts once, where it left from.
fn line_of(tx: &Tx, item: Option<PlanItemType>) -> Option<Line> {
    match (tx.flow, item) {
        (Flow::Transfer, _) if tx.taken_from_savings => Some(Line::Kept),
        (Flow::Transfer | Flow::Ignored, _) => None,
        (Flow::Saving, _) if tx.on_savings_account => None,
        (_, Some(PlanItemType::Fixed | PlanItemType::Variable)) => Some(Line::Spent),
        (_, Some(PlanItemType::Saving)) => Some(Line::Kept),
        (Flow::Income, _) => Some(Line::CameIn),
        (Flow::Expense, _) => Some(Line::Spent),
        (Flow::Saving, _) => Some(Line::Kept),
    }
}

/// Adds up amounts of the same name, whatever its case; largest first.
pub fn by_name(amounts: impl IntoIterator<Item = (String, i64)>) -> Vec<(String, i64)> {
    let mut totals: Vec<(String, i64)> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    for (name, minor) in amounts {
        let place = *places.entry(name.to_lowercase()).or_insert(totals.len());
        match totals.get_mut(place) {
            Some((_, total)) => *total += minor,
            None => totals.push((name, minor)),
        }
    }
    totals.sort_by_key(|(_, minor)| Reverse(*minor));
    totals
}

#[cfg(test)]
#[path = "spending_tests.rs"]
mod tests;
