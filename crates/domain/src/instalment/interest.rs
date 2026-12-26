//! Instalments of one fixed payment, with the interest inside (spec 07,
//! "Interest on instalments"), and the bank's own lines of that interest.
//!
//! Each month asks for the same amount: the interest on what is still owed, the
//! tax on that interest, and capital with the rest. So the capital starts small
//! and grows.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use uuid::Uuid;

use super::Purchase;
use crate::transfer::words::words;

/// 1000% a year.
pub const RATE_MAX: u32 = 1_000_000;
/// 100% of the interest.
pub const TAX_MAX: u32 = 100_000;

/// 100%, in thousandths of a percent.
const WHOLE: i128 = 100_000;
/// 1, as the factors of the payment are kept.
const ONE: i128 = 1_000_000_000_000_000_000;

/// What the bank charges for paying in instalments, in thousandths of a percent:
/// 9.9% is 9900.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Interest {
    /// Of a year, before the tax (TAN).
    rate: u32,
    /// Of the interest.
    tax: u32,
}

impl Interest {
    /// `None` when there is no interest, or more than any bank asks for.
    pub fn new(rate: u32, tax: u32) -> Option<Self> {
        ((1..=RATE_MAX).contains(&rate) && tax <= TAX_MAX).then_some(Self { rate, tax })
    }

    pub fn rate(self) -> u32 {
        self.rate
    }

    pub fn tax(self) -> u32 {
        self.tax
    }

    /// What each of `count` months asks for: `cost × i / (1 − (1 + i)^−count)`,
    /// where `i` is a month's interest with its tax.
    pub fn payment(self, cost_minor: i64, count: u32) -> i64 {
        let month =
            i128::from(self.rate) * (WHOLE + i128::from(self.tax)) * ONE / (12 * WHOLE * WHOLE);
        // What 1 paid at the end of each month is worth today, added up.
        let mut worth = ONE;
        let mut all = 0;
        for _ in 0..count {
            worth = worth * ONE / (ONE + month);
            all += worth;
        }
        rounded(i128::from(cost_minor) * ONE, all.max(1))
    }

    /// A month's interest on what is owed.
    pub fn on(self, owed_minor: i64) -> i64 {
        rounded(i128::from(owed_minor) * i128::from(self.rate), 12 * WHOLE)
    }

    /// The tax on a month's interest.
    pub fn tax_on(self, interest_minor: i64) -> i64 {
        rounded(i128::from(interest_minor) * i128::from(self.tax), WHOLE)
    }
}

/// Of two numbers that aren't below zero, to the nearest; a half goes up.
fn rounded(amount: i128, by: i128) -> i64 {
    i64::try_from((amount + by / 2) / by).unwrap_or(i64::MAX)
}

/* ------------------------------------------------------ the bank's lines */

/// What a line of the bank charges for an instalment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Charge {
    Interest,
    /// The tax on that interest.
    Tax,
}

impl Charge {
    /// What a line says it charges. The tax on the split itself ("IMP DO SELO
    /// S/PAG FRAC") is charged once and is in no instalment, so it is neither.
    fn of(line: &Purchase) -> Option<Self> {
        const INTEREST: &[&str] = &["juro", "juros", "interest"];
        const TAX: &[&str] = &["imposto", "imp", "selo", "iof", "tax"];
        const SPLIT: &[&str] = &["frac", "parcel", "prestac", "instalment", "installment"];
        let who = line.counterparty.as_deref().unwrap_or_default();
        let said = [words(who), words(&line.description)].concat();
        let says = |any: &[&str]| said.iter().any(|word| any.contains(&word.as_str()));
        let splits = || {
            said.iter()
                .any(|word| SPLIT.iter().any(|begins| word.starts_with(begins)))
        };
        match (says(INTEREST), says(TAX)) {
            (true, true) => Some(Self::Tax),
            (true, false) => Some(Self::Interest),
            (false, true) if !splits() => Some(Self::Tax),
            (false, _) => None,
        }
    }
}

/// Which instalment a charge is of: its plan, its number and what it is.
pub type Of = (Uuid, u32, Charge);

/// A charge that a statement should have, as it was worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expected {
    pub of: Of,
    /// The month of the statement.
    pub month: NaiveDate,
    pub amount_minor: i64,
}

/// The bank's line of each charge: on the same statement, saying what it is, and
/// about the amount expected, the closest first. `taken` has the lines that are
/// something else already.
pub fn lines_of<'a>(
    expected: &[Expected],
    lines: impl Iterator<Item = &'a Purchase>,
    taken: &HashSet<Uuid>,
    month_on: impl Fn(NaiveDate) -> NaiveDate,
) -> HashMap<Of, &'a Purchase> {
    let mut pairs = Vec::new();
    for line in lines.filter(|line| !taken.contains(&line.id)) {
        let Some(charge) = Charge::of(line) else {
            continue;
        };
        let month = month_on(line.on);
        for (at, one) in expected.iter().enumerate() {
            let off = (-line.amount_minor).abs_diff(one.amount_minor);
            if one.of.2 == charge && one.month == month && off <= may_be_off(one.amount_minor) {
                pairs.push((off, line.on, line.id, at, line));
            }
        }
    }
    pairs.sort_by_key(|(off, on, id, at, _)| (*off, *on, *id, *at));
    let mut found = HashMap::new();
    let mut used = HashSet::new();
    for (_, _, id, at, line) in pairs {
        let of = expected[at].of;
        if !found.contains_key(&of) && used.insert(id) {
            found.insert(of, line);
        }
    }
    found
}

/// Banks round in their own way, and some count the days of the month.
fn may_be_off(amount_minor: i64) -> u64 {
    (amount_minor.unsigned_abs() / 10).max(2)
}
