//! Rules about money out (spec 03, "From answers to rules"): what the person
//! answered once, for every transaction like it.

use uuid::Uuid;

use super::{
    Tx,
    words::{iban, words},
};
use crate::record::{Invalid, TEXT_MAX_CHARS};

/// The fewest letters and digits a description is recognised by: less is in too
/// many of them.
pub(crate) const DESCRIPTION_MIN_CHARS: usize = 3;

/// "Money from this account to that payee is a transfer to that account", or is
/// never one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub id: Uuid,
    /// The account the money leaves.
    pub account: Uuid,
    pub payee: Payee,
    pub action: Action,
}

/// How a rule knows where the money goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payee {
    /// The counterparty's IBAN, as it is compared.
    Iban(String),
    /// These words, one after the other, in the description.
    Description(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    TransferTo(Uuid),
    NeverTransfer,
}

impl Payee {
    /// From what a person kept or wrote: one of the two, never both.
    pub fn new(iban_text: Option<&str>, description: Option<&str>) -> Result<Self, Invalid> {
        let description = description.map(str::trim).filter(|text| !text.is_empty());
        match (iban(iban_text), description) {
            (Some(iban), None) if iban.len() <= TEXT_MAX_CHARS => Ok(Self::Iban(iban)),
            (None, Some(text)) => {
                if text.chars().count() > TEXT_MAX_CHARS {
                    return Err(Invalid::TextTooLong);
                }
                let says: usize = words(text).iter().map(|word| word.chars().count()).sum();
                if says < DESCRIPTION_MIN_CHARS {
                    return Err(Invalid::RuleInvalid);
                }
                Ok(Self::Description(text.to_owned()))
            }
            _ => Err(Invalid::RuleInvalid),
        }
    }

    /// What to know this money by the next time: the IBAN it went to or, without
    /// one, its description. `None` when neither says enough.
    pub fn of(tx: &Tx) -> Option<Self> {
        let pointed = tx.counterparty_iban.as_deref();
        if iban(pointed).is_some() {
            Self::new(pointed, None).ok()
        } else {
            Self::new(None, Some(&steady(&tx.description))).ok()
        }
    }

    pub fn fits(&self, tx: &Tx) -> bool {
        match self {
            Self::Iban(wanted) => iban(tx.counterparty_iban.as_deref()).as_ref() == Some(wanted),
            Self::Description(wanted) => {
                let wanted = words(wanted);
                !wanted.is_empty()
                    && [words(&tx.description), words(&steady(&tx.description))]
                        .iter()
                        .any(|said| said.windows(wanted.len()).any(|part| part == wanted))
            }
        }
    }

    /// Whether both know the same money.
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Iban(one), Self::Iban(other)) => one == other,
            (Self::Description(one), Self::Description(other)) => words(one) == words(other),
            _ => false,
        }
    }
}

/// The part of a description that stays from one time to the next: without
/// numbers, dates and references.
pub(crate) fn steady(description: &str) -> String {
    let parts: Vec<&str> = description.split_whitespace().collect();
    let numbered = |at: usize| {
        parts
            .get(at)
            .is_some_and(|part| part.chars().any(|c| c.is_ascii_digit()))
    };
    let mut kept: Vec<&str> = parts
        .iter()
        .enumerate()
        .filter(|(at, part)| {
            let dated = is_month(part) && (numbered(at + 1) || (*at > 0 && numbered(at - 1)));
            !numbered(*at) && !dated
        })
        .map(|(_, part)| *part)
        .collect();
    let says_nothing = |part: &&str| words(part).is_empty();
    while kept.last().is_some_and(says_nothing) {
        kept.pop();
    }
    let first = kept.iter().position(|part| !says_nothing(part));
    kept[first.unwrap_or(0)..].join(" ")
}

/// A month as banks write it next to a day, in English and Portuguese.
fn is_month(text: &str) -> bool {
    const MONTHS: &[&str] = &[
        "jan", "feb", "fev", "mar", "apr", "abr", "may", "mai", "jun", "jul", "aug", "ago", "sep",
        "set", "oct", "out", "nov", "dec", "dez",
    ];
    matches!(words(text).as_slice(), [word] if MONTHS.contains(&word.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_changes_each_time_is_left_out_of_a_description() {
        for (description, steady_part) in [
            ("Wallet top-up", "Wallet top-up"),
            ("TRF 05 DEC Ana 000123", "TRF Ana"),
            ("Top-up REF-A12B3 / 2026-12-05", "Top-up"),
            ("- Mar Azul", "Mar Azul"),
            ("12345", ""),
            ("", ""),
        ] {
            assert_eq!(steady(description), steady_part, "{description}");
        }
    }

    #[test]
    fn a_rule_needs_one_thing_that_says_enough() {
        let iban = Payee::new(Some("pt50 0001"), None);
        assert_eq!(iban, Ok(Payee::Iban("PT500001".to_owned())));
        assert!(Payee::new(None, Some(" Top-up ")).is_ok());
        for (iban, description) in [
            (None, None),
            (Some(" "), Some("a -")),
            (Some("PT500001"), Some("Top-up")),
        ] {
            assert_eq!(Payee::new(iban, description), Err(Invalid::RuleInvalid));
        }
        let long = "a".repeat(TEXT_MAX_CHARS + 1);
        assert_eq!(Payee::new(None, Some(&long)), Err(Invalid::TextTooLong));
    }
}
