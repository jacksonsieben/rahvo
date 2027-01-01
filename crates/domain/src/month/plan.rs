//! Plan items (spec 01, "Plan item"): what is expected each month, versioned by
//! period so a past month keeps the plan it had.

use std::collections::BTreeMap;

use chrono::{Datelike, Days, NaiveDate};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::median;
use super::period::Period;
use super::rhythm::Rhythm;
use super::salary::{RECENT, on_day};
use crate::category::CategoryId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanItemType {
    /// An expense the user commits to.
    Fixed,
    /// Money the user commits to put aside.
    Saving,
    /// An envelope for spending.
    Variable,
    /// Money the user expects; never counted before it arrives.
    ExpectedIncome,
}

impl PlanItemType {
    pub const ALL: [Self; 4] = [
        Self::Fixed,
        Self::Saving,
        Self::Variable,
        Self::ExpectedIncome,
    ];

    /// The value stored and sent.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Saving => "saving",
            Self::Variable => "variable",
            Self::ExpectedIncome => "expected_income",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanItem {
    pub id: Uuid,
    pub kind: PlanItemType,
    pub versions: Vec<PlanVersion>,
}

/// What an item is from one period on, until a later version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanVersion {
    /// Applies from the period that starts around this day.
    pub applies_from: NaiveDate,
    pub name: String,
    pub amount_minor: i64,
    /// Roughly when in the month, 1 to 31.
    pub due_day: Option<u32>,
    /// `None` when it comes every month.
    pub rhythm: Option<Rhythm>,
    /// False from the period the item ends in.
    pub active: bool,
    /// The categories whose transactions count against it (spec 05).
    pub categories: Vec<CategoryId>,
    /// Of a saving item: the account the money goes into. What is saved into it
    /// counts against the item.
    pub account: Option<Uuid>,
    /// Written for months from before the user had a plan
    /// ([`PlanItem::extend_back`]): it doesn't make them planned ones.
    pub before_plan: bool,
}

/// "Skip it this month": the item is not expected in the period holding `day`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Skip {
    pub plan_item: Uuid,
    pub day: NaiveDate,
}

/// A change filed under a date still applies to the period that starts up to this
/// many days before it, so one made "from December" holds when December's start
/// moves from the 1st to payday, 27 Nov.
const SAME_PERIOD_DAYS: u64 = 14;

impl PlanItem {
    /// The item as it was in `period`, or `None` if it was not in the plan.
    pub fn in_period(&self, period: &Period) -> Option<&PlanVersion> {
        let until = period.start + Days::new(SAME_PERIOD_DAYS);
        self.versions
            .iter()
            .filter(|version| version.applies_from <= until)
            .max_by_key(|version| version.applies_from)
            .filter(|version| version.active)
    }

    /// Makes the item, as its last version has it, hold also in the months of
    /// `history` ([`super::Ledger::before_plan`]) from the one holding `from`.
    /// What it was in those months is replaced; what it is from the first planned
    /// month on stays, even when that is nothing. `false`, and no change, when
    /// `from` is in none of them or the item has ended.
    pub fn extend_back(&mut self, history: &[Period], from: NaiveDate) -> bool {
        let last = self.versions.iter().max_by_key(|one| one.applies_from);
        let (Some(version), Some(first), Some(end)) = (
            last.filter(|version| version.active).cloned(),
            history.iter().find(|period| period.contains(from)),
            history.last(),
        ) else {
            return false;
        };
        let within = |start: NaiveDate| start + Days::new(SAME_PERIOD_DAYS);
        self.versions
            .retain(|one| !one.before_plan && one.applies_from > within(end.start));
        let planned = end.end + Days::new(1);
        if !self
            .versions
            .iter()
            .any(|one| one.applies_from <= within(planned))
        {
            self.versions.push(PlanVersion {
                applies_from: planned,
                active: false,
                categories: Vec::new(),
                before_plan: true,
                ..version.clone()
            });
        }
        self.versions.push(PlanVersion {
            applies_from: first.start,
            before_plan: true,
            ..version
        });
        self.versions.sort_by_key(|one| one.applies_from);
        true
    }
}

impl PlanVersion {
    /// The day it is due inside `period`, at the latest its last one.
    pub fn due_on(&self, period: &Period) -> Option<NaiveDate> {
        self.due_day.map(|day| due_in(period, day))
    }
}

/// Months with a payment it takes to know an item's usual day.
pub const USUAL_DAY_NEEDS: usize = 2;

/// Day `day` of the month inside `period`, at the latest its last one.
pub fn due_in(period: &Period, day: u32) -> NaiveDate {
    (0..2)
        .map(|months| on_day(period.start, months, day))
        .find(|date| *date >= period.start)
        .unwrap_or(period.start)
        .min(period.end)
}

/// The day of the month an item is usually paid, from the days of its past
/// payments: the first payment of each calendar month, the median of the last
/// [`RECENT`] months. `None` until [`USUAL_DAY_NEEDS`] months have one.
pub fn usual_day(paid_on: impl IntoIterator<Item = NaiveDate>) -> Option<u32> {
    let mut first: BTreeMap<(i32, u32), u32> = BTreeMap::new();
    for date in paid_on {
        first
            .entry((date.year(), date.month()))
            .and_modify(|day| *day = (*day).min(date.day()))
            .or_insert(date.day());
    }
    let days: Vec<i64> = first
        .values()
        .rev()
        .take(RECENT)
        .map(|day| (*day).into())
        .collect();
    if days.len() < USUAL_DAY_NEEDS {
        return None;
    }
    median(&days).and_then(|day| u32::try_from(day).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::month::testing::{d, normal};

    fn version(applies_from: &str, amount_minor: i64, active: bool) -> PlanVersion {
        PlanVersion {
            applies_from: d(applies_from),
            name: "Rent".to_owned(),
            amount_minor,
            due_day: Some(31),
            active,
            categories: Vec::new(),
            account: None,
            before_plan: false,
            rhythm: None,
        }
    }

    #[test]
    fn a_past_month_keeps_the_plan_it_had() {
        let periods = normal().periods();
        let item = PlanItem {
            id: Uuid::from_u128(1),
            kind: PlanItemType::Fixed,
            versions: vec![
                version("2026-10-28", 80_000, true),
                version("2026-11-27", 85_000, true),
            ],
        };
        assert_eq!(item.in_period(&periods[0]).unwrap().amount_minor, 80_000);
        assert_eq!(item.in_period(&periods[1]).unwrap().amount_minor, 85_000);
    }

    #[test]
    fn an_item_starts_and_ends_with_a_period() {
        let periods = normal().periods();
        let mut item = PlanItem {
            id: Uuid::from_u128(1),
            kind: PlanItemType::Fixed,
            versions: vec![version("2026-12-01", 80_000, true)],
        };
        // From "December", which starts on 27 Nov.
        assert_eq!(item.in_period(&periods[0]), None);
        assert!(item.in_period(&periods[1]).is_some());
        item.versions = vec![
            version("2026-10-28", 80_000, true),
            version("2026-11-27", 0, false),
        ];
        assert!(item.in_period(&periods[0]).is_some());
        assert_eq!(item.in_period(&periods[1]), None);
    }

    #[test]
    fn the_due_day_is_found_in_the_period() {
        let periods = normal().periods();
        let mut rent = version("2026-10-28", 80_000, true);
        assert_eq!(rent.due_on(&periods[0]), Some(d("2026-10-31")));
        assert_eq!(rent.due_on(&periods[1]), Some(d("2026-11-30")));
        rent.due_day = Some(1);
        assert_eq!(rent.due_on(&periods[1]), Some(d("2026-12-01")));
        rent.due_day = None;
        assert_eq!(rent.due_on(&periods[1]), None);
    }

    #[test]
    fn the_usual_day_is_the_median_of_the_first_payment_of_each_month() {
        let days = |dates: &[&str]| usual_day(dates.iter().map(|date| d(date)));
        assert_eq!(days(&[]), None);
        // One month is not a habit yet.
        assert_eq!(days(&["2026-11-22"]), None);
        assert_eq!(days(&["2026-10-21", "2026-11-22"]), Some(21));
        assert_eq!(days(&["2026-09-20", "2026-10-22", "2026-11-21"]), Some(21));
        // A second payment in a month does not move it; order does not matter.
        assert_eq!(
            days(&["2026-11-28", "2026-10-21", "2026-11-22", "2026-09-22"]),
            Some(22)
        );
        // Only the last six months.
        assert_eq!(
            days(&[
                "2026-01-02",
                "2026-02-02",
                "2026-03-02",
                "2026-06-20",
                "2026-07-20",
                "2026-08-20",
                "2026-09-20",
                "2026-10-20",
                "2026-11-20",
            ]),
            Some(20)
        );
    }

    #[test]
    fn a_usual_day_is_found_in_the_period() {
        let periods = normal().periods();
        // December runs from 27 Nov to 26 Dec.
        assert_eq!(due_in(&periods[1], 22), d("2026-12-22"));
        assert_eq!(due_in(&periods[1], 28), d("2026-11-28"));
        assert_eq!(due_in(&periods[1], 31), d("2026-11-30"));
    }

    #[test]
    fn types_have_stable_names() {
        for kind in PlanItemType::ALL {
            assert_eq!(PlanItemType::parse(kind.as_str()), Some(kind));
            assert_eq!(serde_json::to_value(kind).unwrap(), kind.as_str());
        }
        assert_eq!(PlanItemType::parse("other"), None);
    }
}
