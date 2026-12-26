//! Rules about money out of an account, or into it (spec 03, "From answers to
//! rules"): what the person said once, for every transaction like it.

use uuid::Uuid;

use super::{
    Tx,
    words::{iban, spaced, words},
};
use crate::record::{Invalid, TEXT_MAX_CHARS};

/// The fewest letters and digits a description is recognised by, in a row: less is
/// in too many of them.
pub(crate) const DESCRIPTION_MIN_CHARS: usize = 3;

/// "Money from this account to that payee is a transfer to that account", or is
/// never one; and the same of money into this account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub id: Uuid,
    /// The account the money leaves or, with [`Way::In`], arrives in.
    pub account: Uuid,
    pub way: Way,
    pub payee: Payee,
    pub action: Action,
}

/// Which way the money of a rule goes, as its account sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Out,
    In,
}

impl Way {
    pub const ALL: [Self; 2] = [Self::Out, Self::In];

    /// The value stored.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Out => "out",
            Self::In => "in",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|way| way.as_str() == value)
    }

    /// The way of an amount; none for nothing at all.
    pub fn of(amount_minor: i64) -> Option<Self> {
        match amount_minor {
            ..0 => Some(Self::Out),
            0 => None,
            1.. => Some(Self::In),
        }
    }

    /// The way of the other side of the same money.
    pub fn other(self) -> Self {
        match self {
            Self::Out => Self::In,
            Self::In => Self::Out,
        }
    }
}

/// How a rule knows where the money goes, or where it comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payee {
    /// The counterparty's IBAN, as it is compared.
    Iban(String),
    /// These words, one after the other, in the description. A `*` stands for
    /// anything, or for nothing: "TRF * Savings", "PoupeUp*".
    Description(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// To this account; from it, when the money comes in.
    TransferWith(Uuid),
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
                let letters = |part: &String| part.chars().filter(|c| *c != ' ').count();
                let says = parts(text).iter().map(letters).max();
                if says.unwrap_or(0) < DESCRIPTION_MIN_CHARS {
                    return Err(Invalid::RuleInvalid);
                }
                Ok(Self::Description(text.to_owned()))
            }
            _ => Err(Invalid::RuleInvalid),
        }
    }

    /// What to know this money by the next time: the IBAN on its other side or,
    /// without one, its description. `None` when neither says enough.
    pub fn of(tx: &Tx) -> Option<Self> {
        Self::known_by(tx.counterparty_iban.as_deref(), &tx.description)
    }

    /// [`Payee::of`], from what the bank wrote.
    pub fn known_by(counterparty_iban: Option<&str>, description: &str) -> Option<Self> {
        if iban(counterparty_iban).is_some() {
            Self::new(counterparty_iban, None).ok()
        } else {
            // A bank's own `*` ("PAYPAL *SHOP") is no wildcard.
            let said = steady(description).replace('*', " ");
            let said: Vec<&str> = said.split_whitespace().collect();
            Self::new(None, Some(&said.join(" "))).ok()
        }
    }

    pub fn fits(&self, tx: &Tx) -> bool {
        match self {
            Self::Iban(wanted) => iban(tx.counterparty_iban.as_deref()).as_ref() == Some(wanted),
            Self::Description(wanted) => {
                let wanted = parts(wanted);
                !wanted.is_empty()
                    && [spaced(&tx.description), spaced(&steady(&tx.description))]
                        .iter()
                        .any(|said| has(said, &wanted))
            }
        }
    }

    /// Whether both know the same money.
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Iban(one), Self::Iban(other)) => one == other,
            (Self::Description(one), Self::Description(other)) => parts(one) == parts(other),
            _ => false,
        }
    }
}

/// What a rule looks for, between its `*`s. Each part begins and ends with a whole
/// word (a space), except where it touches a `*`.
fn parts(wanted: &str) -> Vec<String> {
    let pieces: Vec<&str> = wanted.split('*').collect();
    let last = pieces.len() - 1;
    let mut parts = Vec::new();
    for (at, piece) in pieces.into_iter().enumerate() {
        let said = spaced(piece);
        let mut part = said.as_str();
        if part.trim().is_empty() {
            continue;
        }
        if at > 0 && piece.starts_with(char::is_alphanumeric) {
            part = part.trim_start();
        }
        if at < last && piece.ends_with(char::is_alphanumeric) {
            part = part.trim_end();
        }
        parts.push(part.to_owned());
    }
    parts
}

/// Whether the parts are there, in their order.
fn has(said: &str, parts: &[String]) -> bool {
    let mut rest = said;
    parts.iter().all(|part| {
        let Some(at) = rest.find(part.as_str()) else {
            return false;
        };
        // The space after a word is also the one before the next.
        let end = at + part.trim_end().len();
        rest = &rest[end..];
        true
    })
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
    fn a_star_stands_for_anything() {
        let has = |wanted: &str, said: &str| has(&spaced(said), &parts(wanted));
        for (wanted, said) in [
            ("TRF P PoupeUp", "TRF P PoupeUp 0042"),
            ("TRF P PoupeUp*", "trf p POUPEUP"),
            ("TRF P PoupeUp*", "TRF P PoupeUpFerias"),
            ("TRF * PoupeUp", "TRF DE PoupeUp"),
            ("TRF * PoupeUp", "TRF PoupeUp"),
            ("*UpFer*", "TRF P PoupeUpFérias 12"),
        ] {
            assert!(has(wanted, said), "{wanted} in {said}");
        }
        for (wanted, said) in [
            ("TRF P PoupeUp", "TRF P PoupeUpFerias"),
            ("TRF P PoupeUp*", "TRF DE PoupeUp"),
            ("PoupeUp * TRF", "TRF DE PoupeUp"),
            ("RF*", "TRF DE PoupeUp"),
            ("TRF * TRF", "TRF DE PoupeUp"),
        ] {
            assert!(!has(wanted, said), "{wanted} in {said}");
        }
        // However it is written, it is the same rule; with a star, another one.
        let rule = |text| Payee::new(None, Some(text)).unwrap();
        assert!(rule("trf  p poupeup").is_same(&rule("TRF P PoupeUp")));
        assert!(!rule("TRF P PoupeUp*").is_same(&rule("TRF P PoupeUp")));
        for too_wide in ["*", "a*b*c", "* - *"] {
            assert!(Payee::new(None, Some(too_wide)).is_err(), "{too_wide}");
        }
    }

    #[test]
    fn a_star_of_the_bank_is_no_wildcard() {
        assert_eq!(
            Payee::known_by(None, "PAYPAL *SHOP 0042"),
            Some(Payee::Description("PAYPAL SHOP".to_owned()))
        );
    }

    #[test]
    fn money_goes_out_or_in() {
        for way in Way::ALL {
            assert_eq!(Way::parse(way.as_str()), Some(way));
            assert_ne!(way.other(), way);
        }
        assert_eq!(
            [-1, 0, 1].map(Way::of),
            [Some(Way::Out), None, Some(Way::In)]
        );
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
