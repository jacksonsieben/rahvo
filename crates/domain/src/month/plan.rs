//! Plan items (spec 01, "Plan item"): what is expected each month, versioned by
//! period so a past month keeps the plan it had.

use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::period::Period;
use super::salary::on_day;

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
    /// False from the period the item ends in.
    pub active: bool,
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
}

impl PlanVersion {
    /// The day it is due inside `period`, at the latest its last one.
    pub fn due_on(&self, period: &Period) -> Option<NaiveDate> {
        let day = self.due_day?;
        (0..2)
            .map(|months| on_day(period.start, months, day))
            .find(|date| *date >= period.start)
            .map(|date| date.min(period.end))
    }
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
    fn types_have_stable_names() {
        for kind in PlanItemType::ALL {
            assert_eq!(PlanItemType::parse(kind.as_str()), Some(kind));
            assert_eq!(serde_json::to_value(kind).unwrap(), kind.as_str());
        }
        assert_eq!(PlanItemType::parse("other"), None);
    }
}
