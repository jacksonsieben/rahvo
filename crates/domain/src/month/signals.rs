//! What the month screen points out (spec 04, "Signals").

use chrono::{Days, NaiveDate};

use super::cascade::{ItemLine, ItemStatus};
use super::period::{Ending, Period};
use super::plan::PlanItemType;
use super::salary::{Expected, RECENT};
use super::{Ledger, Month, median};

/// Closed periods it takes to know what is usual.
pub const USUAL_NEEDS: usize = 3;
/// "Clearly above" the usual: this much of it, in percent…
pub const HEAVIER_PCT: i64 = 150;
/// …and at least this much more, in minor units.
pub const HEAVIER_MIN_MINOR: i64 = 5_000;

/// The month is spending more outside its plan than it usually does by this day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heavier {
    /// Unplanned and overrun up to today.
    pub so_far_minor: i64,
    /// The median of the last six closed periods, at the same day.
    pub usual_minor: i64,
    /// Which day of the period today is.
    pub day: i64,
}

/// Enough above the usual to point it out: twice almost nothing is not.
pub(super) fn clearly_above(minor: i64, usual_minor: i64) -> bool {
    minor * 100 > usual_minor * HEAVIER_PCT && minor - usual_minor >= HEAVIER_MIN_MINOR
}

impl Ledger {
    /// Compares the open month with the last closed ones at the same day.
    pub fn heavier(&self, months: &[Month]) -> Option<Heavier> {
        let (open, closed) = months.split_last()?;
        let day = open.period.day_number(self.today);
        let into = Days::new(u64::try_from(day - 1).ok()?);
        let periods: Vec<Period> = months.iter().map(|month| month.period).collect();
        let usual: Vec<i64> = closed
            .iter()
            .rev()
            .take(RECENT)
            .map(|month| self.outside_plan_by(&periods, &month.period, month.period.start + into))
            .collect();
        if usual.len() < USUAL_NEEDS {
            return None;
        }
        let usual_minor = median(&usual)?;
        let so_far_minor = open.cascade.outside_plan_minor();
        clearly_above(so_far_minor, usual_minor).then_some(Heavier {
            so_far_minor,
            usual_minor,
            day,
        })
    }

    fn outside_plan_by(&self, periods: &[Period], period: &Period, until: NaiveDate) -> i64 {
        let rhythms = self.rhythms(periods, until);
        self.cascade(period, None, until, &rhythms)
            .outside_plan_minor()
    }
}

impl Month {
    /// The fixed items whose usual date has passed with no payment, and whatever
    /// doesn't come every month once its own has, while there is still something to
    /// do about it.
    pub fn missing(&self) -> impl Iterator<Item = &ItemLine> {
        let open = !self.period.is_closed();
        self.cascade.items.iter().filter(move |item| {
            open && item.status == ItemStatus::Missing
                && (item.kind == PlanItemType::Fixed || item.rhythm.is_some())
        })
    }

    /// When the salary was expected, if it is late.
    pub fn salary_late(&self) -> Option<Expected> {
        match self.period.ending {
            Ending::Salary {
                expected,
                late: true,
            } => Some(expected),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::month::testing::{d, expense, item_id, linked, normal, over};

    /// Four calendar months of `spent` on the 10th, then December.
    fn history(spent: [i64; 4], december: i64) -> Ledger {
        let mut ledger = Ledger::new(d("2026-12-18"));
        for (month, amount) in (8..12).zip(spent) {
            ledger
                .txs
                .push(expense(&format!("2026-{month:02}-10"), amount));
            // After the 18th: not usual yet by this day.
            ledger
                .txs
                .push(expense(&format!("2026-{month:02}-25"), 90_000));
        }
        ledger.txs.push(expense("2026-12-10", december));
        ledger
    }

    fn heavier(ledger: &Ledger) -> Option<Heavier> {
        ledger.heavier(&ledger.months())
    }

    #[test]
    fn a_month_is_heavier_when_clearly_above_the_usual_at_the_same_day() {
        let found = heavier(&history([14_000, 15_000, 15_000, 80_000], 40_000)).unwrap();
        assert_eq!(found.so_far_minor, 40_000);
        assert_eq!(found.usual_minor, 15_000);
        assert_eq!(found.day, 18);
    }

    #[test]
    fn a_little_above_is_not_heavier() {
        assert_eq!(heavier(&history([15_000; 4], 22_500)), None);
        assert!(heavier(&history([15_000; 4], 22_600)).is_some());
        // Twice almost nothing is still almost nothing.
        assert_eq!(heavier(&history([1_000; 4], 5_900)), None);
        assert!(heavier(&history([1_000; 4], 6_000)).is_some());
    }

    #[test]
    fn nothing_is_usual_before_three_closed_months() {
        let mut ledger = over();
        assert_eq!(heavier(&ledger), None);
        ledger.txs.clear();
        assert_eq!(heavier(&ledger), None);
    }

    #[test]
    fn only_the_last_six_closed_months_are_usual() {
        let mut ledger = Ledger::new(d("2026-12-18"));
        for month in 1..12 {
            let spent = if month < 6 { 90_000 } else { 10_000 };
            ledger
                .txs
                .push(expense(&format!("2026-{month:02}-10"), spent));
        }
        ledger.txs.push(expense("2026-12-10", 30_000));
        assert_eq!(heavier(&ledger).unwrap().usual_minor, 10_000);
    }

    #[test]
    fn a_fixed_item_past_its_date_is_missing_while_the_month_is_open() {
        let mut ledger = normal();
        let names = |ledger: &Ledger| -> Vec<Vec<String>> {
            ledger
                .months()
                .iter()
                .map(|month| month.missing().map(|item| item.name.clone()).collect())
                .collect()
        };
        assert_eq!(names(&ledger), [Vec::<String>::new(), vec![]]);
        ledger.today = d("2026-12-23");
        assert_eq!(names(&ledger), [vec![], vec!["Home insurance".to_owned()]]);
    }

    #[test]
    fn a_fixed_item_without_a_due_day_is_missing_after_its_usual_day() {
        let mut ledger = normal();
        let insurance = ledger
            .plan
            .iter_mut()
            .find(|item| item.id == item_id("Home insurance"))
            .unwrap();
        insurance.versions[0].due_day = None;
        ledger.today = d("2026-12-23");
        let missing = |ledger: &Ledger| -> Vec<String> {
            let months = ledger.months();
            let open = months.last().unwrap();
            open.missing().map(|item| item.name.clone()).collect()
        };
        // Paid once before, on 22 Nov: no usual day yet.
        assert_eq!(missing(&ledger), Vec::<String>::new());
        ledger
            .txs
            .push(linked("Home insurance", "2026-10-22", 12_000));
        assert_eq!(missing(&ledger), ["Home insurance"]);
    }

    #[test]
    fn the_salary_is_late_after_its_window_and_three_days() {
        let mut ledger = normal();
        assert_eq!(ledger.months()[1].salary_late(), None);
        ledger.today = d("2027-01-02");
        let month = ledger.months().pop().unwrap();
        let expected = month.salary_late().unwrap();
        assert!(expected.from <= expected.on && expected.on <= expected.to);
        assert_eq!(
            month
                .cascade
                .per_day_minor(month.period.days_left(ledger.today)),
            None
        );
    }
}
