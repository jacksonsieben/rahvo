//! Where a period and its year will land (spec 06, "Projection"): what is
//! booked, what the plan still expects, and what is usually spent outside it.
//!
//! An estimate, never a fact: the actual figures replace it at close.

use chrono::{Datelike, Days, Months, NaiveDate};
use uuid::Uuid;

use super::cascade::{ItemLine, ItemStatus};
use super::period::{Ending, Period};
use super::plan::PlanItemType;
use super::rhythm::{Outlook, Rhythms};
use super::spending::{Analysis, Lines, usual_of};
use super::{Ledger, day_before, median};

/// The first day of a period with a projection.
pub const FROM_DAY: i64 = 5;
/// How many arrivals of the main income say what the next ones bring.
const ARRIVALS: usize = 3;

/// What the rest of the period's unplanned spending is taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// What is usual from this day to the end of a period.
    Usual,
    /// The pace of this period, until enough periods have closed: rough.
    Pace,
    /// The salary's day has come and it has not: nothing after today is assumed.
    NoEndDate,
}

/// The open period at close. Amounts are in minor units, spending is positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Close {
    pub method: Method,
    pub spent_so_far_minor: i64,
    pub fixed_to_come_minor: i64,
    /// What is left in the envelopes.
    pub variable_to_come_minor: i64,
    pub unplanned_so_far_minor: i64,
    pub unplanned_to_come_minor: i64,
    pub spent_minor: i64,
    /// Goes to Kept, not to Spent.
    pub saving_to_come_minor: i64,
    /// The month's Free now, and what it comes to.
    pub free_now_minor: i64,
    pub free_minor: i64,
}

/// The periods named after the months of one calendar year.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Year {
    pub year: i32,
    pub start: NaiveDate,
    /// The last day of its last period, as far as is known.
    pub end: NaiveDate,
    /// How many of its periods have started, with the open one.
    pub started: usize,
    /// How many are still to start.
    pub to_come: usize,
    pub so_far: Lines,
    /// `None` when the open period has no projection, or when nothing says what
    /// the periods to come bring in.
    pub projected: Option<ProjectedYear>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectedYear {
    /// The whole year.
    pub lines: Lines,
    /// The part of the periods still to start.
    pub to_come: Lines,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Projection {
    /// `None` in the first days: too little to say anything.
    pub close: Option<Close>,
    pub year: Year,
}

impl Analysis<'_> {
    /// Where the open period and its year will land. `None` without any period.
    /// It takes every transaction: the plan belongs to no account.
    pub fn projection(&self) -> Option<Projection> {
        let open = self.periods.last()?;
        let close = self.close(open);
        Some(Projection {
            close,
            year: self.year(open, close.as_ref()),
        })
    }

    fn close(&self, open: &Period) -> Option<Close> {
        let ledger = self.ledger;
        let day = open.day_number(ledger.today);
        if day < FROM_DAY {
            return None;
        }
        let cascade = ledger.months().pop()?.cascade;
        let to_come = |kind| -> i64 { cascade.items_of(kind).map(still_to_come).sum() };
        let unplanned_so_far_minor = cascade.unplanned_minor;
        let days_to_come = open.len_days() - day;
        let (method, unplanned) = if days_to_come < 0 {
            (Method::NoEndDate, 0)
        } else if let Some(usual) = self.usual_unplanned_after(day) {
            (Method::Usual, usual)
        } else {
            (Method::Pace, unplanned_so_far_minor * days_to_come / day)
        };
        // More money back than spent is nothing to count on.
        let unplanned_to_come_minor = unplanned.max(0);
        let spent_so_far_minor = self.lines_of(self.periods.len() - 1).spent_minor;
        let instalments = ledger.instalments_minor(open);
        let fixed_to_come_minor = to_come(PlanItemType::Fixed) + instalments;
        let variable_to_come_minor = to_come(PlanItemType::Variable);
        Some(Close {
            method,
            spent_so_far_minor,
            fixed_to_come_minor,
            variable_to_come_minor,
            unplanned_so_far_minor,
            unplanned_to_come_minor,
            spent_minor: spent_so_far_minor
                + fixed_to_come_minor
                + variable_to_come_minor
                + unplanned_to_come_minor,
            saving_to_come_minor: to_come(PlanItemType::Saving),
            free_now_minor: cascade.free_now_minor,
            free_minor: cascade.free_now_minor - unplanned_to_come_minor,
        })
    }

    /// What is usually spent outside the plan after day `day` of a period; after
    /// day 0, in a whole one.
    fn usual_unplanned_after(&self, day: i64) -> Option<i64> {
        let after: Vec<i64> = self
            .baseline(self.periods.len().checked_sub(1)?)
            .map(|period| {
                // What a plan item takes changes nothing of what is outside the plan.
                let unplanned = |until| {
                    self.ledger
                        .cascade(period, None, until, &Rhythms::default())
                        .unplanned_minor
                };
                let by_day = match u64::try_from(day - 1) {
                    Ok(into) => unplanned(period.start + Days::new(into)),
                    Err(_) => 0,
                };
                unplanned(period.end) - by_day
            })
            .collect();
        usual_of(&after)
    }

    fn year(&self, open: &Period, close: Option<&Close>) -> Year {
        let year = open.month.year();
        let of_year: Vec<usize> = (0..self.periods.len())
            .filter(|at| self.periods[*at].month.year() == year)
            .collect();
        let so_far: Lines = of_year.iter().map(|at| self.lines_of(*at)).sum();
        let next = self.ledger.periods_after(open);
        let projected = close.and_then(|close| {
            let still = Lines {
                came_in_minor: 0,
                spent_minor: close.spent_minor - close.spent_so_far_minor,
                kept_minor: close.saving_to_come_minor,
            };
            let to_come = self.to_come(open, close, &next)?;
            Some(ProjectedYear {
                lines: so_far + still + to_come,
                to_come,
            })
        });
        Year {
            year,
            start: of_year
                .first()
                .map_or(open.start, |at| self.periods[*at].start),
            end: next.last().map_or(open.end, |last| last.end),
            started: of_year.len(),
            to_come: next.len(),
            so_far,
            projected,
        }
    }

    /// The periods still to start, by the plan as it stands for each.
    fn to_come(&self, open: &Period, close: &Close, next: &[Period]) -> Option<Lines> {
        if next.is_empty() {
            return Some(Lines::default());
        }
        let income = self.ledger.usual_income()?;
        let unplanned = self
            .usual_unplanned_after(0)
            .unwrap_or_else(|| {
                close.unplanned_so_far_minor * open.len_days() / open.day_number(self.ledger.today)
            })
            .max(0);
        // The open period comes first there.
        let outlook = self.ledger.outlook(next.len() + 1);
        Some(
            next.iter()
                .enumerate()
                .map(|(at, period)| {
                    let planned = |kind| self.ledger.planned(kind, period, &outlook, at + 1);
                    Lines {
                        came_in_minor: income + planned(PlanItemType::ExpectedIncome),
                        spent_minor: planned(PlanItemType::Fixed)
                            + self.ledger.instalments_minor(period)
                            + planned(PlanItemType::Variable)
                            + unplanned,
                        kept_minor: planned(PlanItemType::Saving),
                    }
                })
                .sum(),
        )
    }
}

/// What the plan still expects of an item: all of it until it is paid, what is
/// left of an envelope, and nothing of a skipped one.
fn still_to_come(item: &ItemLine) -> i64 {
    // Whatever was put aside for it: that is not spent.
    if let Some(of) = item.rhythm.as_ref().filter(|of| of.rhythm.is_some()) {
        return of.to_come_minor;
    }
    match item.status {
        ItemStatus::Due | ItemStatus::Missing => item.planned_minor,
        ItemStatus::Envelope => (item.planned_minor - item.actual_minor).max(0),
        ItemStatus::Paid
        | ItemStatus::Skipped
        | ItemStatus::PutAside
        | ItemStatus::Moved
        | ItemStatus::Ended => 0,
    }
}

impl Ledger {
    /// The instalments still to come in a period.
    fn instalments_minor(&self, period: &Period) -> i64 {
        self.to_come_in(period.start, period.end)
            .map(|tx| -tx.amount_minor)
            .sum()
    }

    /// The periods of the open one's year that have not started, as expected.
    fn periods_after(&self, open: &Period) -> Vec<Period> {
        let left = 12 - open.month.month();
        self.periods_from(open).take(left as usize).collect()
    }

    /// The periods after the open one, as expected.
    pub(super) fn periods_from(&self, open: &Period) -> impl Iterator<Item = Period> + use<> {
        let rhythm = self
            .main_income
            .as_ref()
            .map(|source| source.rhythm(&self.arrival_dates()));
        let next_start = move |start: NaiveDate| match &rhythm {
            Some(rhythm) => rhythm.next_after(start),
            None => start + Months::new(1),
        };
        let mut start = open.end + Days::new(1);
        let month = open.month;
        (1..).map(move |ahead| {
            let next = next_start(start);
            let period = Period {
                start,
                end: day_before(next),
                ending: Ending::CalendarMonth,
                month: month + Months::new(ahead),
            };
            start = next;
            period
        })
    }

    /// What the main income usually brings: the median of its last arrivals.
    fn usual_income(&self) -> Option<i64> {
        let source = self.main_income.as_ref()?;
        let booked: Vec<_> = self.booked_by(self.today).cloned().collect();
        let amounts: Vec<i64> = source
            .starts(&booked)
            .iter()
            .rev()
            .take(ARRIVALS)
            .map(|tx| tx.amount_minor)
            .collect();
        Some(median(&amounts).unwrap_or(source.expected_minor))
    }

    /// What the plan has of a kind in a period to come, the one at `at` in
    /// `outlook`. An item that doesn't come every month counts when it falls in it.
    /// An expected income that is the main one is counted there already.
    pub(super) fn planned(
        &self,
        kind: PlanItemType,
        period: &Period,
        outlook: &Outlook,
        at: usize,
    ) -> i64 {
        let arrivals = match &self.main_income {
            Some(source) if kind == PlanItemType::ExpectedIncome => source.arrivals(&self.txs),
            _ => Vec::new(),
        };
        let is_main = |item: Uuid| arrivals.iter().any(|tx| tx.plan_item == Some(item));
        let monthly: i64 = self
            .plan
            .iter()
            .filter(|item| item.kind == kind && !is_main(item.id))
            .filter_map(|item| item.in_period(period))
            .filter(|version| version.rhythm.is_none())
            .map(|version| version.amount_minor)
            .sum();
        let falls: i64 = outlook
            .items
            .iter()
            .filter(|item| item.kind == kind && !is_main(item.id))
            .flat_map(|item| &item.falls)
            .filter(|(period, _)| *period == at)
            .map(|(_, fall)| fall.amount_minor)
            .sum();
        monthly + falls
    }
}

#[cfg(test)]
#[path = "projection_tests.rs"]
mod tests;
