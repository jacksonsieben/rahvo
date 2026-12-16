//! Carry-over (spec 04, "Closing a period and carrying over"): what the next
//! period starts with.

use chrono::NaiveDate;

use super::period::Period;

/// How much of a closed period's result goes into the next.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Carry {
    #[default]
    All,
    Nothing,
    /// This much of it, in minor units and without a sign.
    Part(i64),
}

impl Carry {
    /// What is carried out of `result`, with its sign. A part is never more than
    /// the result itself, even if that shrinks after the choice was made.
    pub fn of(self, result_minor: i64) -> i64 {
        match self {
            Self::All => result_minor,
            Self::Nothing => 0,
            Self::Part(amount) => amount.clamp(0, result_minor.abs()) * result_minor.signum(),
        }
    }
}

/// The user's choice for the period holding `day`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CarryChoice {
    pub day: NaiveDate,
    pub carry: Carry,
}

/// The choice made for `period`, if any; everything carries until the user says
/// otherwise.
pub(super) fn choice_for(period: &Period, choices: &[CarryChoice]) -> Option<Carry> {
    choices
        .iter()
        .filter(|choice| period.contains(choice.day))
        .max_by_key(|choice| choice.day)
        .map(|choice| choice.carry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::month::testing::{d, expense, normal};

    #[test]
    fn all_nothing_or_part() {
        assert_eq!(Carry::All.of(-8_000), -8_000);
        assert_eq!(Carry::All.of(3_500), 3_500);
        assert_eq!(Carry::Nothing.of(-8_000), 0);
        assert_eq!(Carry::Part(4_000).of(-8_000), -4_000);
        assert_eq!(Carry::Part(4_000).of(8_000), 4_000);
        assert_eq!(Carry::Part(9_000).of(-8_000), -8_000);
        assert_eq!(Carry::Part(4_000).of(0), 0);
        assert_eq!(Carry::Part(-1).of(8_000), 0);
    }

    #[test]
    fn by_default_the_result_carries_into_the_next_month() {
        let months = normal().months();
        // The first month in Rahvo has nothing to carry from.
        assert_eq!(months[0].cascade.carried_minor, None);
        assert_eq!(months[0].cascade.free_now_minor, -8_000);
        assert_eq!(months[0].carry, Carry::All);
        assert_eq!(months[1].cascade.carried_minor, Some(-8_000));
    }

    #[test]
    fn opting_out_is_per_period() {
        let mut ledger = normal();
        let november = ledger.periods()[0];
        for (carry, carried) in [(Carry::Nothing, 0), (Carry::Part(3_000), -3_000)] {
            ledger.carry_choices = vec![CarryChoice {
                day: november.anchor(),
                carry,
            }];
            let months = ledger.months();
            assert_eq!(months[1].cascade.carried_minor, Some(carried));
            // November keeps its result whatever December starts with.
            assert_eq!(months[0].cascade.free_now_minor, -8_000);
            assert_eq!(months[1].carry, Carry::All);
        }
    }

    #[test]
    fn choosing_all_is_a_choice_too() {
        let mut ledger = normal();
        assert!(!ledger.months()[0].carry_chosen);
        ledger.carry_choices = vec![CarryChoice {
            day: ledger.periods()[0].anchor(),
            carry: Carry::All,
        }];
        let months = ledger.months();
        assert!(months[0].carry_chosen && !months[1].carry_chosen);
        assert_eq!(months[1].cascade.carried_minor, Some(-8_000));
    }

    #[test]
    fn changing_an_old_month_recomputes_every_month_after_it() {
        let mut ledger = normal();
        ledger.main_income = None;
        ledger.today = d("2027-02-10");
        let before: Vec<i64> = free(&ledger);
        ledger.txs.push(expense("2026-10-29", 1_000));
        let after = free(&ledger);
        assert!(before.len() >= 4);
        assert!(before.iter().zip(&after).all(|(b, a)| b - a == 1_000));
        // Until a month in between carries nothing.
        ledger.carry_choices = vec![CarryChoice {
            day: d("2026-11-15"),
            carry: Carry::Nothing,
        }];
        let stopped = free(&ledger);
        assert_eq!(stopped[1], after[1]);
        assert_eq!(stopped[2], after[2] - after[1]);
    }

    fn free(ledger: &crate::month::Ledger) -> Vec<i64> {
        ledger
            .months()
            .iter()
            .map(|m| m.cascade.free_now_minor)
            .collect()
    }

    #[test]
    fn a_choice_stays_with_its_month_when_the_start_moves() {
        let mut ledger = normal();
        ledger.carry_choices = vec![CarryChoice {
            day: ledger.periods()[0].anchor(),
            carry: Carry::Nothing,
        }];
        ledger
            .start_overrides
            .push(crate::month::period::StartOverride {
                starts_on: d("2026-12-01"),
                replaces: Some(d("2026-11-27")),
            });
        assert_eq!(ledger.months()[0].carry, Carry::Nothing);
        assert_eq!(ledger.months()[1].carry, Carry::All);
    }
}
