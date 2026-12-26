//! How sure it is that a debit and a credit are one movement (spec 03, "Signals
//! and confidence").

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use uuid::Uuid;

use super::{
    Account, CARD_LATE_DAYS, DAYS_AFTER, DAYS_BEFORE, Pool, Rejection, Tx,
    rates::{Money, UNIT, converts, near},
    words::{iban, same_name, says_transfer},
};

/* What each signal is worth, in percent. */
const SAME_AMOUNT: i32 = 40;
const CONVERTED_AMOUNT: i32 = 30;
const POINTS_AT: i32 = 30;
const POINTS_ELSEWHERE: i32 = -30;
const SHARED_REFERENCE: i32 = 60;
const OWN_NAME: i32 = 10;
const WORDING: i32 = 5;

/// A transaction with what its score needs, worked out once.
pub(super) struct Side<'a> {
    pub tx: &'a Tx,
    pub account: &'a Account,
    account_iban: Option<String>,
    pub counterparty_iban: Option<String>,
    pub own_name: bool,
    wording: bool,
}

impl Side<'_> {
    fn money(&self) -> Money<'_> {
        Money {
            minor: self.tx.amount_minor.abs(),
            currency: &self.account.currency,
        }
    }
}

/// A debit and a credit that can be one movement, by their places in
/// [`Scorer::sides`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Candidate {
    pub debit: usize,
    pub credit: usize,
    pub confidence_pct: u32,
    /// Days between the two.
    pub apart: i64,
    pub signals: Signals,
}

/// What speaks for (or against) two transactions being one movement, besides
/// their dates: to say why a pair is asked about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Signals {
    /// The amounts are in two currencies, and one is worth the other. Otherwise
    /// they are the same.
    pub converted: bool,
    /// The debit names the credit's account by its IBAN.
    pub debit_points: bool,
    /// The credit names the debit's account by its IBAN.
    pub credit_points: bool,
    /// The debit names an account that is none of the person's.
    pub points_elsewhere: bool,
    pub reference: bool,
    pub own_name: bool,
    pub wording: bool,
    /// The debit left the account that usually pays the credit's card.
    pub pays_card: bool,
    /// The credit is what the last closed statement of its card, of this month,
    /// asks for.
    pub statement: Option<NaiveDate>,
}

/// One thing a score is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reason {
    pub why: Why,
    /// What it adds, in percent; below zero, it takes away.
    pub pct: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    SameAmount,
    Converted,
    /// This many days between the two.
    DaysApart(i64),
    DebitIban,
    CreditIban,
    OtherIban,
    Reference,
    OwnName,
    Wording,
    PaysCard,
    /// The total of the statement of this month.
    StatementTotal(NaiveDate),
}

impl Signals {
    /// What each is worth; the card's two are the user's to change.
    fn reasons(&self, to: &Account) -> Vec<Reason> {
        let (payer, total) = to
            .card
            .as_ref()
            .map_or((0, 0), |card| (card.payer_pct, card.total_pct));
        let own = |pct: u32| i32::try_from(pct).unwrap_or(0);
        let amount = if self.converted {
            (Why::Converted, CONVERTED_AMOUNT)
        } else {
            (Why::SameAmount, SAME_AMOUNT)
        };
        let mut all = vec![amount];
        all.extend(
            [
                (self.debit_points, Why::DebitIban, POINTS_AT),
                (self.points_elsewhere, Why::OtherIban, POINTS_ELSEWHERE),
                (self.credit_points, Why::CreditIban, POINTS_AT),
                (self.reference, Why::Reference, SHARED_REFERENCE),
                (self.own_name, Why::OwnName, OWN_NAME),
                (self.wording, Why::Wording, WORDING),
                (self.pays_card, Why::PaysCard, own(payer)),
            ]
            .into_iter()
            .filter_map(|(there, why, pct)| there.then_some((why, pct))),
        );
        all.extend(
            self.statement
                .map(|month| (Why::StatementTotal(month), own(total))),
        );
        all.into_iter()
            .map(|(why, pct)| Reason { why, pct })
            .collect()
    }
}

/// What the days between the two are worth; `None` when they are too many.
fn date_pct(days: i64) -> Option<i32> {
    Some(match days {
        0 => 20,
        1 => 15,
        2..=3 => 10,
        4..=DAYS_AFTER => 5,
        _ if (-DAYS_BEFORE..0).contains(&days) => 5,
        _ => return None,
    })
}

pub(super) struct Scorer<'a> {
    pool: &'a Pool,
    pub sides: Vec<Side<'a>>,
    pub own_ibans: HashSet<String>,
    /// A debit and a credit that are no pair.
    rejected: HashSet<(Uuid, Uuid)>,
    /// A transaction and the account of the one it is no pair with.
    apart_from: HashSet<(Uuid, Uuid)>,
    /// A transaction that is no money to or from an account, whatever is there.
    one_sided: HashSet<(Uuid, Uuid)>,
}

impl<'a> Scorer<'a> {
    pub fn new(pool: &'a Pool) -> Self {
        let accounts: HashMap<Uuid, &Account> = pool.accounts.iter().map(|a| (a.id, a)).collect();
        let sides = pool
            .txs
            .iter()
            .filter_map(|tx| {
                let account = *accounts.get(&tx.account)?;
                let name = tx.counterparty_name.as_deref().unwrap_or_default();
                Some(Side {
                    tx,
                    account,
                    account_iban: iban(account.iban.as_deref()),
                    counterparty_iban: iban(tx.counterparty_iban.as_deref()),
                    own_name: pool.own_names.iter().any(|own| same_name(own, name)),
                    wording: says_transfer(&tx.description),
                })
            })
            .collect();
        let mut rejected = HashSet::new();
        let mut apart_from = HashSet::new();
        let mut one_sided = HashSet::new();
        // "Between my accounts", said since, is the last word.
        let said = |tx: Uuid, account: Uuid| pool.said.get(&tx) == Some(&account);
        for rejection in &pool.rejections {
            match *rejection {
                Rejection::Pair {
                    debit,
                    debit_account,
                    credit,
                    credit_account,
                } if said(debit, credit_account) || said(credit, debit_account) => {}
                Rejection::OneSided { tx, account } if said(tx, account) => {}
                Rejection::Pair {
                    debit,
                    debit_account,
                    credit,
                    credit_account,
                } => {
                    rejected.insert((debit, credit));
                    apart_from.insert((debit, credit_account));
                    apart_from.insert((credit, debit_account));
                }
                Rejection::OneSided { tx, account } => {
                    one_sided.insert((tx, account));
                }
            }
        }
        Self {
            pool,
            sides,
            own_ibans: pool
                .accounts
                .iter()
                .filter_map(|account| iban(account.iban.as_deref()))
                .collect(),
            rejected,
            apart_from,
            one_sided,
        }
    }

    /// Whether the user said this transaction is no money to or from that account.
    pub fn is_apart_from(&self, tx: Uuid, account: Uuid) -> bool {
        self.apart_from.contains(&(tx, account)) || self.one_sided.contains(&(tx, account))
    }

    pub fn is_rejected(&self, debit: &Tx, credit: &Tx) -> bool {
        self.rejected.contains(&(debit.id, credit.id))
            || self.one_sided.contains(&(debit.id, credit.account))
            || self.one_sided.contains(&(credit.id, debit.account))
    }

    /// Every debit with every credit it can go with.
    pub fn candidates(&self) -> Vec<Candidate> {
        // Most credits are ruled out by their amount: only the ones in another
        // currency are looked at one by one.
        let mut exact: HashMap<(&str, i64), Vec<usize>> = HashMap::new();
        let mut by_currency: HashMap<&str, Vec<usize>> = HashMap::new();
        for (index, side) in self.sides.iter().enumerate() {
            if side.tx.amount_minor > 0 {
                let currency = side.account.currency.as_str();
                exact
                    .entry((currency, side.tx.amount_minor))
                    .or_default()
                    .push(index);
                by_currency.entry(currency).or_default().push(index);
            }
        }
        let mut found = Vec::new();
        for (debit, side) in self.sides.iter().enumerate() {
            if side.tx.amount_minor >= 0 {
                continue;
            }
            let currency = side.account.currency.as_str();
            let same = exact.get(&(currency, -side.tx.amount_minor));
            let others = by_currency
                .iter()
                .filter(|(other, _)| **other != currency)
                .flat_map(|(_, credits)| credits);
            found.extend(
                same.into_iter()
                    .flatten()
                    .chain(others)
                    .filter_map(|&credit| self.score(debit, credit)),
            );
        }
        found
    }

    /// [`Scorer::score`] of two transactions, whichever of them is the debit.
    pub fn of_two(&self, one: usize, other: usize) -> Option<Candidate> {
        match [one, other].map(|at| self.sides[at].tx.amount_minor.signum()) {
            [-1, 1] => self.score(one, other),
            [1, -1] => self.score(other, one),
            _ => None,
        }
    }

    /// `None` when they can't be one movement.
    pub fn score(&self, debit: usize, credit: usize) -> Option<Candidate> {
        let (from, to) = (&self.sides[debit], &self.sides[credit]);
        // The date first: it rules out the most, for the least work.
        let days = days_between(from.tx, to.tx);
        self.compare(debit, credit, days, date_pct(days)?)
    }

    /// A payment that a card booked after the window: worth asking about, never
    /// sure.
    pub fn late(&self, debit: usize, credit: usize) -> Option<Candidate> {
        let (from, to) = (&self.sides[debit], &self.sides[credit]);
        let days = days_between(from.tx, to.tx);
        let late = to.account.card.is_some() && (DAYS_AFTER + 1..=CARD_LATE_DAYS).contains(&days);
        late.then(|| self.compare(debit, credit, days, 0)).flatten()
    }

    fn compare(&self, debit: usize, credit: usize, days: i64, date: i32) -> Option<Candidate> {
        let (from, to) = (&self.sides[debit], &self.sides[credit]);
        if from.account.id == to.account.id || self.is_rejected(from.tx, to.tx) {
            return None;
        }
        let converted = from.account.currency != to.account.currency;
        let fits = if converted {
            self.converted(from, to)
        } else {
            from.tx.amount_minor == -to.tx.amount_minor
        };
        if !fits {
            return None;
        }

        let pointed = from.counterparty_iban.as_ref();
        let signals = Signals {
            converted,
            debit_points: pointed.is_some() && pointed == to.account_iban.as_ref(),
            credit_points: to.counterparty_iban.is_some()
                && to.counterparty_iban == from.account_iban,
            points_elsewhere: pointed.is_some_and(|iban| !self.own_ibans.contains(iban)),
            reference: from
                .tx
                .references
                .iter()
                .any(|reference| to.tx.references.contains(reference)),
            own_name: from.own_name || to.own_name,
            wording: from.wording || to.wording,
            pays_card: to
                .account
                .card
                .as_ref()
                .is_some_and(|card| card.pays_from == Some(from.account.id)),
            statement: to
                .account
                .card
                .as_ref()
                .and_then(|card| card.paid_on(to.tx.booked_on))
                .filter(|paid| paid.total_minor == to.tx.amount_minor)
                .map(|paid| paid.month),
        };
        let reasons = signals.reasons(to.account);
        let score = date + reasons.iter().map(|reason| reason.pct).sum::<i32>();
        Some(Candidate {
            debit,
            credit,
            confidence_pct: score.clamp(0, 100).unsigned_abs(),
            apart: days.abs(),
            signals,
        })
    }

    /// Whether the amounts are about the same, whatever the days: a fee may have
    /// been taken on the way.
    pub fn about_as_much(&self, from: &Side<'_>, to: &Side<'_>) -> bool {
        if from.account.currency == to.account.currency {
            near(to.money().minor.into(), from.money().minor.into())
        } else {
            self.converted(from, to)
        }
    }

    /// Whether the credit is what the debit was worth: by what the provider says
    /// of the exchange, else by that day's reference rate.
    fn converted(&self, from: &Side<'_>, to: &Side<'_>) -> bool {
        let (debit, credit) = (from.money(), to.money());
        for (side, other) in [(from, credit), (to, debit)] {
            if let Some((currency, minor)) = &side.tx.conversion.instructed
                && currency == other.currency
            {
                return near(other.minor.into(), i128::from(minor.unsigned_abs()));
            }
        }
        for side in [from, to] {
            if let Some((unit, rate)) = &side.tx.conversion.rate {
                if unit == debit.currency {
                    return converts(debit, credit, *rate, UNIT);
                }
                if unit == credit.currency {
                    return converts(debit, credit, UNIT, *rate);
                }
            }
        }
        self.pool
            .rates
            .fits(from.tx.booked_on, debit, credit)
            .unwrap_or(false)
    }
}

impl Pool {
    /// Why a debit and a credit are one movement, and how sure that is.
    pub fn reasons(&self, debit: Uuid, credit: Uuid) -> Option<(u32, Vec<Reason>)> {
        let scorer = Scorer::new(self);
        let at = |id| scorer.sides.iter().position(|side| side.tx.id == id);
        let (debit, credit) = (at(debit)?, at(credit)?);
        let found = scorer.score(debit, credit)?;
        let mut reasons = found.signals.reasons(scorer.sides[credit].account);
        let days = days_between(scorer.sides[debit].tx, scorer.sides[credit].tx);
        let date = Reason {
            why: Why::DaysApart(found.apart),
            pct: date_pct(days)?,
        };
        reasons.insert(1, date);
        Some((found.confidence_pct, reasons))
    }
}

/// From the debit to the credit; negative when the credit came first. By value
/// date when both have one.
fn days_between(debit: &Tx, credit: &Tx) -> i64 {
    let (from, to): (NaiveDate, NaiveDate) = match (debit.value_on, credit.value_on) {
        (Some(from), Some(to)) => (from, to),
        _ => (debit.booked_on, credit.booked_on),
    };
    (to - from).num_days()
}
