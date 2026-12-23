//! Exchange rates, only to tell whether two amounts can be one movement. No
//! total is ever converted with them.

use std::collections::{BTreeMap, HashMap};

use chrono::{Days, NaiveDate};

use super::TOLERANCE_PCT;
use crate::sync::decimals;

/// The currency every reference rate is against.
pub const BASE: &str = "EUR";
/// How old the last published rate may be: over a long weekend there is none.
const STALE_DAYS: u64 = 10;
const ONE: i64 = 1_000_000_000;

/// How much of one currency a unit of another is, in billionths: an integer, so
/// the same amounts always give the same answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate(i64);

impl Rate {
    /// A decimal as banks write it (`"1.0845"`). `None` when it is no positive
    /// number, or an absurd one.
    pub fn parse(text: &str) -> Option<Self> {
        let (whole, fraction) = text.trim().split_once('.').unwrap_or((text.trim(), ""));
        let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
        if whole.is_empty() || whole.len() > 9 || !digits(whole) || !digits(fraction) {
            return None;
        }
        let fraction = &fraction[..fraction.len().min(9)];
        let whole: i64 = whole.parse().ok()?;
        let billionths: i64 = format!("{fraction:0<9}").parse().ok()?;
        Self::from_billionths(whole * ONE + billionths)
    }

    pub fn from_billionths(value: i64) -> Option<Self> {
        (value > 0).then_some(Self(value))
    }

    pub fn billionths(self) -> i64 {
        self.0
    }
}

/// The reference rates of each day: how much of a currency one euro is.
#[derive(Debug, Clone, Default)]
pub struct Rates(BTreeMap<NaiveDate, HashMap<String, Rate>>);

impl Rates {
    pub fn add(&mut self, day: NaiveDate, currency: &str, per_euro: Rate) {
        self.0
            .entry(day)
            .or_default()
            .insert(currency.to_owned(), per_euro);
    }

    /// How much of `from` and of `to` one euro was on that day, or on the last
    /// one before it with both.
    fn on(&self, day: NaiveDate, from: &str, to: &str) -> Option<(Rate, Rate)> {
        self.0
            .range(day - Days::new(STALE_DAYS)..=day)
            .rev()
            .find_map(|(_, rates)| {
                let of = |currency: &str| match currency {
                    BASE => Some(Rate(ONE)),
                    other => rates.get(other).copied(),
                };
                Some((of(from)?, of(to)?))
            })
    }

    /// Whether `credit` is what `debit` was worth on that day, give or take the
    /// tolerance. Without a rate there is no telling.
    pub(super) fn fits(&self, day: NaiveDate, debit: Money<'_>, credit: Money<'_>) -> Option<bool> {
        let (from, to) = self.on(day, debit.currency, credit.currency)?;
        Some(converts(debit, credit, to, from))
    }
}

/// An amount without a sign, in minor units.
#[derive(Debug, Clone, Copy)]
pub(super) struct Money<'a> {
    pub minor: i64,
    pub currency: &'a str,
}

/// Whether `credit` is `debit` × `times` ÷ `over`, give or take the tolerance.
pub(super) fn converts(debit: Money<'_>, credit: Money<'_>, times: Rate, over: Rate) -> bool {
    // Both sides of the comparison are scaled alike instead of divided, so
    // nothing is rounded. The largest amount and rate leave room in an i128.
    let scale = |currency| 10_i128.pow(decimals(currency));
    near(
        i128::from(credit.minor) * i128::from(over.0) * scale(debit.currency),
        i128::from(debit.minor) * i128::from(times.0) * scale(credit.currency),
    )
}

/// Whether an amount is the expected one, give or take the tolerance.
pub(super) fn near(actual: i128, expected: i128) -> bool {
    (actual - expected).abs() * 100 <= expected * TOLERANCE_PCT
}

/// One unit of a currency, as a rate that changes nothing.
pub(super) const UNIT: Rate = Rate(ONE);

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: &str) -> NaiveDate {
        day.parse().unwrap()
    }

    fn eur(minor: i64) -> Money<'static> {
        Money {
            minor,
            currency: "EUR",
        }
    }

    #[test]
    fn a_rate_is_a_positive_decimal() {
        assert_eq!(Rate::parse("1.0845").unwrap().billionths(), 1_084_500_000);
        assert_eq!(Rate::parse(" 172 ").unwrap().billionths(), 172 * ONE);
        assert_eq!(
            Rate::parse("0.12345678912").unwrap().billionths(),
            123_456_789
        );
        for text in ["", "0", "0.0", "-1", "1,2", "N/A", "1234567890", ".5"] {
            assert_eq!(Rate::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_conversion_fits_within_three_percent() {
        let mut rates = Rates::default();
        rates.add(d("2026-12-08"), "BRL", Rate::parse("6.2").unwrap());
        let fits = |minor| {
            let credit = Money {
                minor,
                currency: "BRL",
            };
            rates.fits(d("2026-12-08"), eur(20_000), credit)
        };
        // 200 EUR are 1 240 BRL; 3 % of them, 37.20.
        assert_eq!(fits(123_640), Some(true));
        assert_eq!(fits(120_280), Some(true));
        assert_eq!(fits(120_279), Some(false));
        assert_eq!(fits(127_720), Some(true));
        assert_eq!(fits(127_721), Some(false));
    }

    #[test]
    fn two_currencies_other_than_the_euro_and_other_decimals() {
        let mut rates = Rates::default();
        rates.add(d("2026-12-08"), "USD", Rate::parse("1.069").unwrap());
        rates.add(d("2026-12-08"), "JPY", Rate::parse("172.84").unwrap());
        // 100 USD are 16 168 yen, which have no cents.
        let fits = |minor| {
            let (debit, credit) = (
                Money {
                    minor: 10_000,
                    currency: "USD",
                },
                Money {
                    minor,
                    currency: "JPY",
                },
            );
            rates.fits(d("2026-12-08"), debit, credit)
        };
        assert_eq!(fits(16_168), Some(true));
        assert_eq!(fits(1_616_800), Some(false));
    }

    #[test]
    fn a_weekend_uses_the_last_rate_and_an_old_one_is_none() {
        let mut rates = Rates::default();
        rates.add(d("2026-12-04"), "BRL", Rate::parse("6.2").unwrap());
        let credit = Money {
            minor: 62_000,
            currency: "BRL",
        };
        let fits = |day| rates.fits(d(day), eur(10_000), credit);
        assert_eq!(fits("2026-12-06"), Some(true));
        assert_eq!(fits("2026-12-14"), Some(true));
        assert_eq!(fits("2026-12-15"), None);
        assert_eq!(fits("2026-12-03"), None);
    }

    #[test]
    fn the_largest_amounts_do_not_overflow() {
        let huge = Rate::parse("999999999.999999999").unwrap();
        let most = crate::record::AMOUNT_MAX_MINOR;
        let money = |currency| Money {
            minor: most,
            currency,
        };
        assert!(converts(money("KWD"), money("KWD"), huge, huge));
    }
}
