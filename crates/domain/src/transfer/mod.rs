//! Money moving between a person's own accounts
//! ([spec 03](../../../../docs/spec/03-transfers.md)): which debit goes with
//! which credit, how sure that is, and whether it counts without asking.
//!
//! [`Pool::matched`] always looks at the whole history, so its result depends
//! on the data and never on the order in which it arrived. The caller brings the
//! transactions and stores what comes out.

#[cfg(test)]
mod card_tests;
mod choose;
#[cfg(test)]
mod examples;
mod question;
pub mod rates;
pub mod rule;
#[cfg(test)]
mod rule_tests;
mod score;
pub(crate) mod words;

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use crate::{annotation::AnnotationSource, flow::Flow, month::plan::PlanItemType};
use rates::{Rate, Rates};
use rule::Rule;

pub use question::{Choice, Question};
pub use score::{Reason, Signals, Why};

/// Stored with each transfer found. Raise it with any change to what is found:
/// everybody's transfers are then worked out again.
pub const MATCHER_VERSION: i32 = 4;

/// Confidence is in percent. From this on, a pair that has no rival counts
/// without asking.
pub const ACCEPT_PCT: u32 = 85;
/// Below this, a pair is not even suggested.
pub const SUGGEST_PCT: u32 = 50;
/// A rival this close makes a pair ambiguous.
pub const MARGIN_PCT: u32 = 10;
/// How many days before its debit a credit may be booked: banks cut their day
/// at different hours.
pub const DAYS_BEFORE: i64 = 1;
/// How many days after its debit a credit may be booked.
pub const DAYS_AFTER: i64 = 5;
/// How many days after its debit a card may book its payment for the two to be
/// asked about. Past the window they are never paired on their own.
pub const CARD_LATE_DAYS: i64 = 30;
/// How far from the expected amount one in another currency may be, in percent.
pub const TOLERANCE_PCT: i128 = 3;
/// Money on its way to an account that is synced.
pub const IN_TRANSIT_PCT: u32 = 90;
/// Money to or from an account whose own side is never seen.
pub const ONE_SIDED_PCT: u32 = 95;
/// What a rule says.
pub const RULE_PCT: u32 = 100;

/// One of the person's accounts, whether it is synced or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: Uuid,
    pub currency: String,
    pub iban: Option<String>,
    /// The day from which what moves on it is seen: its history's start, when it
    /// is synced and tracked. `None` for an account kept by hand, an untracked
    /// one, or one not synced yet: nothing is expected to show up there.
    pub seen_from: Option<NaiveDate>,
    /// Whether it counts in the month. What moves on an untracked account can
    /// still be the other side of a transfer; nothing is asked about it alone.
    pub tracked: bool,
    /// Only for a credit card.
    pub card: Option<Card>,
}

/// What helps to know the payment of a credit card (spec 07, "Paying the
/// statement"): it has no IBAN to go by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// The account that usually pays it.
    pub pays_from: Option<Uuid>,
    /// What each signal is worth, in percent: the user may change them.
    pub payer_pct: u32,
    pub total_pct: u32,
    /// The closed statements, oldest first.
    pub closed: Vec<Total>,
    /// The first day anything is known of it. What was paid before is an expense:
    /// the purchases behind it were never seen.
    pub since: NaiveDate,
}

/// What a statement asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Total {
    /// The month it is named after.
    pub month: NaiveDate,
    pub closes_on: NaiveDate,
    pub total_minor: i64,
}

impl Card {
    /// The statement that money coming in on `day` pays: the last closed one.
    pub fn paid_on(&self, day: NaiveDate) -> Option<&Total> {
        self.closed.iter().rev().find(|one| one.closes_on < day)
    }
}

impl Account {
    /// Whether what was paid to it on `day` may be paid to a card that nobody
    /// knew of yet.
    fn is_card_unknown_on(&self, day: NaiveDate) -> bool {
        let unseen = self.seen_from.is_none();
        self.card
            .as_ref()
            .is_some_and(|card| unseen && day < card.since)
    }
}

/// A booked transaction that may be one side of a transfer ([`takes_part`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tx {
    pub id: Uuid,
    pub account: Uuid,
    pub booked_on: NaiveDate,
    pub value_on: Option<NaiveDate>,
    /// In the account's currency; negative is money out.
    pub amount_minor: i64,
    pub description: String,
    pub counterparty_name: Option<String>,
    pub counterparty_iban: Option<String>,
    pub conversion: Conversion,
    /// What the provider calls this movement on both of its sides, when it does.
    pub references: Vec<String>,
    /// When Rahvo first had it: the order within a day.
    pub seen_at: DateTime<Utc>,
}

/// What the provider says about an exchange of currencies.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Conversion {
    /// One unit of this currency is that much of the other one.
    pub rate: Option<(String, Rate)>,
    /// The amount asked for in the other currency, in minor units.
    pub instructed: Option<(String, i64)>,
}

/// "Not a transfer": what the user said, never proposed again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    /// These two are not the sides of one movement. Neither side alone is then
    /// money to or from the other's account.
    Pair {
        debit: Uuid,
        debit_account: Uuid,
        credit: Uuid,
        credit_account: Uuid,
    },
    /// This transaction is no money to or from that account.
    OneSided { tx: Uuid, account: Uuid },
}

/// Everything the transfers of one person are worked out from.
#[derive(Debug, Clone, Default)]
pub struct Pool {
    pub accounts: Vec<Account>,
    pub txs: Vec<Tx>,
    /// How banks may write the person's name.
    pub own_names: Vec<String>,
    pub rejections: Vec<Rejection>,
    /// In the person's order: the first that fits a transaction decides.
    pub rules: Vec<Rule>,
    /// "Between my accounts": the account that the person said is on the other
    /// side of a transaction. Before any rule.
    pub said: HashMap<Uuid, Uuid>,
    /// "Wait longer": until which day not to ask about money that left with this
    /// transaction and hasn't arrived.
    pub waits: HashMap<Uuid, NaiveDate>,
    /// IBANs in the person's name that they said are not theirs.
    pub declined_ibans: Vec<String>,
    /// Only needed when the accounts hold more than one currency.
    pub rates: Rates,
    pub today: NaiveDate,
}

/// The sides of a transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sides {
    Pair {
        debit: Uuid,
        credit: Uuid,
    },
    /// Money out to an own account where the other side isn't seen, or not yet.
    To {
        debit: Uuid,
        account: Uuid,
    },
    /// Money in from an own account where the other side isn't seen.
    From {
        credit: Uuid,
        account: Uuid,
    },
}

/// Why a transfer found doesn't count until the user answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Review {
    /// Not sure enough.
    Unsure,
    /// Another transaction fits about as well.
    Ambiguous,
    /// The money left for a synced account and never showed up there.
    NotArrived,
}

impl Review {
    pub const ALL: [Self; 3] = [Self::Unsure, Self::Ambiguous, Self::NotArrived];

    /// The value stored.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unsure => "unsure",
            Self::Ambiguous => "ambiguous",
            Self::NotArrived => "not_arrived",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|why| why.as_str() == value)
    }
}

/// A transfer the matcher found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transfer {
    pub sides: Sides,
    pub confidence_pct: u32,
    /// `None`: it counts, without asking.
    pub review: Option<Review>,
    /// The rule that says so.
    pub rule: Option<Uuid>,
}

/// What comes out of a [`Pool`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Matched {
    /// The ones to ask about included.
    pub transfers: Vec<Transfer>,
    /// What to ask, the newest money first.
    pub questions: Vec<Question>,
    /// The transactions of [`Pool::said`] whose other side was found, with it. The
    /// others are one-sided: the person said so, and nothing is asked.
    pub said: Vec<(Uuid, Uuid)>,
}

/// Whether a transaction may be matched at all, from what was said about it. One
/// the user or a rule called something else is that; so is the payment (or the
/// refund) either of them linked to a plan item, unless the item is a saving.
pub fn takes_part(stated: Option<(Flow, AnnotationSource)>, linked: Option<PlanItemType>) -> bool {
    let free = match stated {
        None | Some((Flow::Transfer, AnnotationSource::User)) => true,
        Some((flow, source)) => flow != Flow::Ignored && source == AnnotationSource::Suggestion,
    };
    free && linked.is_none_or(|kind| kind == PlanItemType::Saving)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_user_or_a_rule_said_is_not_matched() {
        use AnnotationSource::{Rule, User};
        assert!(takes_part(None, None));
        assert!(takes_part(Some((Flow::Transfer, User)), None));
        for flow in [Flow::Expense, Flow::Income, Flow::Ignored] {
            assert!(!takes_part(Some((flow, User)), None), "{flow:?}");
        }
        for flow in Flow::ALL {
            assert!(!takes_part(Some((flow, Rule)), None), "{flow:?}");
        }
    }

    #[test]
    fn a_payment_of_the_plan_is_not_matched_unless_it_is_a_saving() {
        assert!(takes_part(None, Some(PlanItemType::Saving)));
        for kind in [
            PlanItemType::Fixed,
            PlanItemType::Variable,
            PlanItemType::ExpectedIncome,
        ] {
            assert!(!takes_part(None, Some(kind)), "{kind:?}");
        }
    }

    #[test]
    fn a_review_has_a_stored_value() {
        for why in Review::ALL {
            assert_eq!(Review::parse(why.as_str()), Some(why));
        }
        assert_eq!(Review::parse("sure"), None);
    }
}
