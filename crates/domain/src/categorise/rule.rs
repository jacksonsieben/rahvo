//! Rules about categories (spec 05): what the user said once, for every
//! transaction like it.

use std::collections::HashMap;

use chrono::Datelike;
use uuid::Uuid;

use super::{Tx, name_key};
use crate::{
    category::{Categories, CategoryId, CategoryKind, Refused},
    record::{self, AMOUNT_MAX_MINOR, Invalid, TEXT_MAX_CHARS},
    transfer::{
        rule::{DESCRIPTION_MIN_CHARS, steady},
        words::{iban, words},
    },
};

/// "What fits these conditions is of this category."
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub id: Uuid,
    pub when: Conditions,
    pub category: CategoryId,
}

/// What a transaction has to be for a rule to fit it: all of these.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Conditions {
    /// The counterparty's name, whatever its case, accents and legal form.
    pub payee: Option<String>,
    /// These words, one after the other, in the description or in the
    /// counterparty's name.
    pub description: Option<String>,
    /// The counterparty's IBAN.
    pub iban: Option<String>,
    pub account: Option<Uuid>,
    pub side: Option<Side>,
    pub amount: Option<Amounts>,
    pub days: Option<Days>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Out,
    In,
}

impl Side {
    /// The value stored and sent.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Out => "out",
            Self::In => "in",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::Out, Self::In]
            .into_iter()
            .find(|side| side.as_str() == value)
    }

    fn of(amount_minor: i64) -> Self {
        if amount_minor < 0 {
            Self::Out
        } else {
            Self::In
        }
    }

    fn kind(self) -> CategoryKind {
        match self {
            Self::Out => CategoryKind::Expense,
            Self::In => CategoryKind::Income,
        }
    }
}

/// Amounts of one currency, whatever the side, without the limits themselves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Amounts {
    pub currency: String,
    pub above_minor: Option<i64>,
    pub below_minor: Option<i64>,
}

/// Days of the month, both included. From the 28th to the 3rd goes through the
/// month's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Days {
    pub from: u32,
    pub to: u32,
}

impl Days {
    fn contains(self, day: u32) -> bool {
        if self.from <= self.to {
            (self.from..=self.to).contains(&day)
        } else {
            day >= self.from || day <= self.to
        }
    }

    fn contains_all(self, other: Self) -> bool {
        (1..=31).all(|day| !other.contains(day) || self.contains(day))
    }
}

fn text(value: Option<String>) -> Result<Option<String>, Invalid> {
    record::optional_text(value.as_deref())
}

impl Conditions {
    /// As they are kept, from what a person kept or wrote.
    pub fn check(self) -> Result<Self, Invalid> {
        let payee = text(self.payee)?;
        if payee
            .as_deref()
            .is_some_and(|name| name_key(name).is_none())
        {
            return Err(Invalid::RuleInvalid);
        }
        let description = text(self.description)?;
        if let Some(description) = &description {
            let says: usize = words(description).iter().map(|w| w.chars().count()).sum();
            if says < DESCRIPTION_MIN_CHARS {
                return Err(Invalid::RuleInvalid);
            }
        }
        let iban = iban(self.iban.as_deref());
        if iban
            .as_ref()
            .is_some_and(|iban| iban.len() > TEXT_MAX_CHARS)
        {
            return Err(Invalid::TextTooLong);
        }
        let amount = self.amount.map(Amounts::check).transpose()?.flatten();
        if let Some(Days { from, to }) = self.days
            && !((1..=31).contains(&from) && (1..=31).contains(&to))
        {
            return Err(Invalid::RuleDaysInvalid);
        }
        let checked = Self {
            payee,
            description,
            iban,
            amount,
            ..self
        };
        // The side alone would be every expense there is.
        let says_which = checked
            != Self {
                side: checked.side,
                ..Self::default()
            };
        if says_which {
            Ok(checked)
        } else {
            Err(Invalid::RuleEmpty)
        }
    }

    /// The ways to know the next payment like this one, the surest first: its
    /// IBAN, its payee, what its description says each time. Empty when none of
    /// them says enough.
    pub fn offers(tx: &Tx) -> Vec<Self> {
        let none = Self::default;
        [
            Self {
                iban: tx.counterparty_iban.clone(),
                ..none()
            },
            Self {
                payee: tx.counterparty_name.clone(),
                ..none()
            },
            Self {
                description: Some(steady(&tx.description)),
                ..none()
            },
        ]
        .into_iter()
        .filter_map(|when| when.check().ok())
        .collect()
    }

    pub fn fits(&self, tx: &Tx) -> bool {
        self.payee.as_deref().is_none_or(|payee| {
            let theirs = tx.counterparty_name.as_deref().and_then(name_key);
            theirs.is_some() && theirs == name_key(payee)
        }) && self.description.as_deref().is_none_or(|wanted| {
            let wanted = words(wanted);
            [
                tx.description.as_str(),
                &steady(&tx.description),
                tx.counterparty_name.as_deref().unwrap_or_default(),
            ]
            .iter()
            .any(|said| within(&words(said), &wanted))
        }) && self
            .iban
            .as_ref()
            .is_none_or(|wanted| iban(tx.counterparty_iban.as_deref()).as_ref() == Some(wanted))
            && self.account.is_none_or(|account| account == tx.account)
            && self
                .side
                .is_none_or(|side| side == Side::of(tx.amount_minor))
            && self.amount.as_ref().is_none_or(|amount| {
                amount.currency == tx.currency && amount.contains(tx.amount_minor)
            })
            && self
                .days
                .is_none_or(|days| days.contains(tx.booked_on.day()))
    }

    /// Whether both fit the same transactions, by what they say.
    pub fn is_same(&self, other: &Self) -> bool {
        self.compared() == other.compared()
    }

    /// Whether everything these fit, `other` fits too, and not the other way
    /// round.
    pub fn narrows(&self, other: &Self) -> bool {
        fn inside<T>(ours: &Option<T>, theirs: &Option<T>, fits: impl Fn(&T, &T) -> bool) -> bool {
            match (ours, theirs) {
                (_, None) => true,
                (Some(ours), Some(theirs)) => fits(ours, theirs),
                (None, Some(_)) => false,
            }
        }
        !self.is_same(other)
            && inside(&self.payee, &other.payee, |a, b| name_key(a) == name_key(b))
            && inside(&self.description, &other.description, |a, b| {
                within(&words(a), &words(b))
            })
            && inside(&self.iban, &other.iban, PartialEq::eq)
            && inside(&self.account, &other.account, PartialEq::eq)
            && inside(&self.side, &other.side, PartialEq::eq)
            && inside(&self.amount, &other.amount, |a, b| {
                a.currency == b.currency
                    && inside(&a.above_minor, &b.above_minor, |a, b| a >= b)
                    && inside(&a.below_minor, &b.below_minor, |a, b| a <= b)
            })
            && inside(&self.days, &other.days, |a, b| b.contains_all(*a))
    }

    fn compared(&self) -> Self {
        Self {
            payee: self.payee.as_deref().and_then(name_key),
            description: self
                .description
                .as_deref()
                .map(|text| words(text).join(" ")),
            ..self.clone()
        }
    }

    /// Whether what they fit can be of this category: money in is no expense.
    pub fn check_category(
        &self,
        categories: &Categories,
        category: CategoryId,
    ) -> Result<(), Refused> {
        let kind = categories.kind(category).ok_or(Refused::NotFound)?;
        if self.side.is_none_or(|side| side.kind() == kind) {
            Ok(())
        } else {
            Err(Refused::WrongKind)
        }
    }
}

/// Whether the words of `part` are in `all`, one after the other.
fn within(all: &[String], part: &[String]) -> bool {
    !part.is_empty() && all.windows(part.len()).any(|some| some == part)
}

impl Amounts {
    /// `None` without a limit: every amount is.
    fn check(self) -> Result<Option<Self>, Invalid> {
        let limits = [self.above_minor, self.below_minor];
        if limits == [None, None] {
            return Ok(None);
        }
        let known = limits
            .into_iter()
            .flatten()
            .all(|minor| (0..=AMOUNT_MAX_MINOR).contains(&minor));
        let between = match (self.above_minor, self.below_minor) {
            (Some(above), Some(below)) => above < below,
            _ => true,
        };
        if !known || !between {
            return Err(Invalid::AmountInvalid);
        }
        Ok(Some(Self {
            currency: record::currency(&self.currency)?,
            ..self
        }))
    }

    fn contains(&self, amount_minor: i64) -> bool {
        let amount = amount_minor.saturating_abs();
        self.above_minor.is_none_or(|above| amount > above)
            && self.below_minor.is_none_or(|below| amount < below)
    }
}

impl Rule {
    /// Whether it says the category of this transaction, when the user doesn't.
    pub fn sets(&self, categories: &Categories, tx: &Tx) -> bool {
        tx.kind().is_some() && categories.kind(self.category) == tx.kind() && self.when.fits(tx)
    }
}

/// Where a rule offered with a choice goes, so that it holds for the
/// transaction it was offered with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// This rule is about the same transactions: it takes the category.
    Instead(Uuid),
    /// Just before this rule, which would decide first.
    Before(Uuid),
    Last,
}

/// Where a new rule goes among `rules`, in the user's order. `txs` are the
/// transactions it was offered with.
pub fn place(
    categories: &Categories,
    rules: &[Rule],
    when: &Conditions,
    category: CategoryId,
    txs: &[&Tx],
) -> Place {
    let kind = categories.kind(category);
    let of_kind = |rule: &&Rule| categories.kind(rule.category) == kind;
    if let Some(same) = rules
        .iter()
        .filter(of_kind)
        .find(|rule| rule.when.is_same(when))
    {
        return Place::Instead(same.id);
    }
    rules
        .iter()
        .filter(of_kind)
        .find(|rule| {
            categories.resolve(rule.category) != categories.resolve(category)
                && txs.iter().any(|tx| rule.when.fits(tx))
        })
        .map_or(Place::Last, |first| Place::Before(first.id))
}

/// How many transactions each rule fits but an earlier one decides: a rule that
/// sets nothing may only be too far down.
pub fn overtaken(categories: &Categories, rules: &[Rule], txs: &[Tx]) -> HashMap<Uuid, usize> {
    let mut overtaken = HashMap::new();
    for tx in txs.iter().filter(|tx| tx.chosen.is_none()) {
        let fitting = rules.iter().filter(|rule| rule.sets(categories, tx));
        for rule in fitting.skip(1) {
            *overtaken.entry(rule.id).or_default() += 1;
        }
    }
    overtaken
}
