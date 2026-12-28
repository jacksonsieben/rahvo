//! The month ([spec 04](../../../../docs/spec/04-month.md)): which period a day
//! belongs to, how much of it is still free, and what the next one starts with.
//!
//! Everything is derived from a [`Ledger`] at read time; the caller brings the
//! transactions, what the user decided, and today's date.

pub mod carry;
pub mod cascade;
pub mod period;
pub mod plan;
pub mod projection;
pub mod salary;
pub mod signals;
pub mod spending;

use std::collections::{HashMap, HashSet};

use chrono::{Days, NaiveDate};
use uuid::Uuid;

use crate::{
    category::{Categories, CategoryId},
    flow::Flow,
    record::AccountKind,
};
use carry::{Carry, CarryChoice};
use cascade::Cascade;
use period::{Period, StartOverride};
use plan::{PlanItem, Skip};
use salary::{MainIncome, Payer};

/// A booked transaction, with what Rahvo and the user made of it. All of a
/// ledger's transactions are in one currency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tx {
    pub id: Uuid,
    /// Decides which period it falls in.
    pub booked_on: NaiveDate,
    /// In minor units; negative is money out.
    pub amount_minor: i64,
    pub flow: Flow,
    /// The plan item it is linked to.
    pub plan_item: Option<Uuid>,
    /// The category it counts in ([`Categories::counted`]).
    pub category: Option<CategoryId>,
    /// Booked on a savings or investment account: the receiving side of a saving
    /// whose other side already counted it.
    pub on_savings_account: bool,
    /// The side of a transfer that says money was taken out of savings
    /// ([`crate::flow::takes_from_savings`]): only one side of it does.
    pub taken_from_savings: bool,
    /// Of a saving that left this account: the account it went into.
    pub saved_into: Option<Uuid>,
    pub payer: Payer,
}

/// Whether the month sees a transaction at all. What is booked on an investment
/// account (dividends, interest, fees, deposits) shows there and nowhere else: a
/// deposit counts where it left, and only money taken out to spend counts here
/// (spec 08, "The month").
pub fn is_seen(on: AccountKind, taken_from_savings: bool) -> bool {
    on != AccountKind::Investment || taken_from_savings
}

/// What a user's months are worked out from.
#[derive(Debug, Clone)]
pub struct Ledger {
    /// Anything booked after this day has not happened yet.
    pub today: NaiveDate,
    pub txs: Vec<Tx>,
    pub plan: Vec<PlanItem>,
    pub categories: Categories,
    pub skips: Vec<Skip>,
    /// Until there is one, periods are calendar months.
    pub main_income: Option<MainIncome>,
    pub start_overrides: Vec<StartOverride>,
    pub carry_choices: Vec<CarryChoice>,
    /// What the bank reports as not booked yet, in minor units, negative out.
    /// Counted in the open month's Free now as an estimate (spec 02, "Pending
    /// transactions").
    pub pending: Vec<i64>,
    /// The ones in `txs` that are an instalment of a card purchase: committed, so
    /// they count on the Fixed line and against no plan item (spec 07).
    pub instalments: HashSet<Uuid>,
    /// The instalments that haven't been billed yet, each on the day it will.
    /// One whose day passed is late, and still expected.
    pub to_come: Vec<Tx>,
}

/// Instalments of the period after the open one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Committed {
    pub count: usize,
    pub amount_minor: i64,
}

/// One period with its figures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Month {
    pub period: Period,
    pub cascade: Cascade,
    /// How much of this month's result the next one starts with: the default, or
    /// the user's choice.
    pub carry: Carry,
    /// The user made that choice, even when it is the default.
    pub carry_chosen: bool,
}

impl Ledger {
    pub fn new(today: NaiveDate) -> Self {
        Self {
            today,
            txs: Vec::new(),
            plan: Vec::new(),
            categories: Categories::default(),
            skips: Vec::new(),
            main_income: None,
            start_overrides: Vec::new(),
            carry_choices: Vec::new(),
            pending: Vec::new(),
            instalments: HashSet::new(),
            to_come: Vec::new(),
        }
    }

    /// The plan item each transaction linked to none counts against, because one
    /// covers its category in that month (spec 05, "Categories and plan items").
    pub fn items_by_category(&self) -> HashMap<Uuid, Uuid> {
        let mut found = HashMap::new();
        for period in self.periods() {
            let coverage = self.categories.coverage(&self.plan, &period);
            for tx in &self.txs {
                if tx.plan_item.is_some()
                    || self.instalments.contains(&tx.id)
                    || !period.contains(tx.booked_on)
                {
                    continue;
                }
                if let Some(item) = tx
                    .category
                    .and_then(|category| coverage.item(&self.categories, category))
                {
                    found.insert(tx.id, item);
                }
            }
        }
        found
    }

    /// The saving item each saving linked to none counts against, because in that
    /// month the item puts money aside into the account it went into (spec 04,
    /// "Saving is committed, not spent"). Two items into one account: the first.
    pub fn items_by_account(&self) -> HashMap<Uuid, Uuid> {
        let mut found = HashMap::new();
        for period in self.periods() {
            let into: Vec<(Uuid, Uuid)> = self
                .plan
                .iter()
                .filter(|item| item.kind == plan::PlanItemType::Saving)
                .filter_map(|item| Some((item.in_period(&period)?.account?, item.id)))
                .collect();
            if into.is_empty() {
                continue;
            }
            for tx in &self.txs {
                if tx.plan_item.is_some()
                    || tx.flow != Flow::Saving
                    || tx.amount_minor >= 0
                    || !period.contains(tx.booked_on)
                {
                    continue;
                }
                let item = tx
                    .saved_into
                    .and_then(|account| into.iter().find(|(to, _)| *to == account));
                if let Some((_, item)) = item {
                    found.insert(tx.id, *item);
                }
            }
        }
        found
    }

    /// What each category amounts to in `period`, without its children: spent,
    /// less what came back, or received.
    pub fn category_totals(&self, period: &Period) -> HashMap<CategoryId, i64> {
        let mut totals = HashMap::new();
        for tx in self.booked_by(self.today) {
            let Some(category) = tx.category.filter(|_| period.contains(tx.booked_on)) else {
                continue;
            };
            *totals.entry(category).or_default() += match tx.flow {
                Flow::Income => tx.amount_minor,
                _ => -tx.amount_minor,
            };
        }
        totals
    }

    /// Every month from the first data to today, oldest first; the last one is
    /// the open one. Empty while there is no data at all.
    ///
    /// Each month carries from the one before it, so a changed choice or a late
    /// transaction in an old month reaches every month after it.
    pub fn months(&self) -> Vec<Month> {
        let mut carried = None;
        let periods = self.periods();
        let open = periods.len().checked_sub(1);
        periods
            .into_iter()
            .enumerate()
            .map(|(index, period)| {
                let mut cascade = self.cascade(&period, carried, self.today);
                if Some(index) == open && period.contains(self.today) {
                    cascade.add_pending(&self.pending);
                }
                let chosen = carry::choice_for(&period, &self.carry_choices);
                let carry = chosen.unwrap_or_default();
                carried = Some(carry.of(cascade.free_now_minor));
                Month {
                    period,
                    cascade,
                    carry,
                    carry_chosen: chosen.is_some(),
                }
            })
            .collect()
    }

    /// The instalments still to come from one day to another, both included.
    fn to_come_in(&self, from: NaiveDate, to: NaiveDate) -> impl Iterator<Item = &Tx> {
        self.to_come
            .iter()
            .filter(move |tx| (from..=to).contains(&tx.booked_on))
    }

    /// What the period after the open one has committed already. `None` when it
    /// is nothing.
    pub fn committed_next(&self) -> Option<Committed> {
        let open = self.periods().pop()?;
        let next = self.periods_from(&open).next()?;
        let amounts: Vec<i64> = self
            .to_come_in(next.start, next.end)
            .map(|tx| -tx.amount_minor)
            .collect();
        (!amounts.is_empty()).then(|| Committed {
            count: amounts.len(),
            amount_minor: amounts.iter().sum(),
        })
    }

    /// The transactions that have happened by `until`.
    fn booked_by(&self, until: NaiveDate) -> impl Iterator<Item = &Tx> {
        let until = until.min(self.today);
        self.txs.iter().filter(move |tx| tx.booked_on <= until)
    }
}

/// The middle value, or the mean of the two middle ones (rounded toward zero).
fn median(values: &[i64]) -> Option<i64> {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let half = sorted.len() / 2;
    match sorted.len() {
        0 => None,
        n if n % 2 == 1 => Some(sorted[half]),
        _ => Some((sorted[half - 1] + sorted[half]) / 2),
    }
}

/// Whole days from `from` to `to`; negative when `to` is earlier.
fn days_between(from: NaiveDate, to: NaiveDate) -> i64 {
    (to - from).num_days()
}

fn day_before(date: NaiveDate) -> NaiveDate {
    date - Days::new(1)
}

#[cfg(test)]
pub(crate) mod testing;

#[cfg(test)]
mod tests {
    use super::median;

    #[test]
    fn the_median_is_the_middle() {
        assert_eq!(median(&[]), None);
        assert_eq!(median(&[3, 1, 2]), Some(2));
        assert_eq!(median(&[4, 1, 2, 3]), Some(2));
    }
}
