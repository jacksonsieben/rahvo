//! What a person may write into the record and the plan by hand (spec 01).

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::month::{plan::PlanItemType, rhythm::Rhythm};

/// The most characters of a name or a description.
pub const TEXT_MAX_CHARS: usize = 254;
/// The largest amount, in minor units: far above any real one, and far below
/// where a sum of them could overflow.
pub const AMOUNT_MAX_MINOR: i64 = 10_000_000_000_000;

/// What kind of place an account is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    Checking,
    Savings,
    Investment,
    /// A debt: its balance is below zero when something is owed (spec 07).
    CreditCard,
    /// A meal card, such as Edenred Refeição (spec 10): money the employer
    /// loads, spent only on food. Rahvo adds one when it connects the card.
    MealCard,
}

impl AccountKind {
    pub const ALL: [Self; 5] = [
        Self::Checking,
        Self::Savings,
        Self::Investment,
        Self::CreditCard,
        Self::MealCard,
    ];

    /// The value stored and sent.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Checking => "checking",
            Self::Savings => "savings",
            Self::Investment => "investment",
            Self::CreditCard => "credit_card",
            Self::MealCard => "meal_card",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }

    /// Whether money moved into it is saving, not spending.
    pub fn holds_savings(self) -> bool {
        matches!(self, Self::Savings | Self::Investment)
    }
}

/// Why an input is refused. Each has a stable code the app translates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    NameMissing,
    TextTooLong,
    AmountInvalid,
    CurrencyInvalid,
    IbanInvalid,
    DateInvalid,
    DueDayInvalid,
    ClosingDayInvalid,
    RuleInvalid,
    RepeatInvalid,
    RuleEmpty,
    RuleDaysInvalid,
}

impl Invalid {
    /// The error code the API answers, stable snake_case.
    pub fn code(self) -> &'static str {
        match self {
            Self::NameMissing => "name_missing",
            Self::TextTooLong => "text_too_long",
            Self::AmountInvalid => "amount_invalid",
            Self::CurrencyInvalid => "currency_invalid",
            Self::IbanInvalid => "iban_invalid",
            Self::DateInvalid => "date_invalid",
            Self::DueDayInvalid => "due_day_invalid",
            Self::ClosingDayInvalid => "closing_day_invalid",
            Self::RuleInvalid => "rule_invalid",
            Self::RepeatInvalid => "repeat_invalid",
            Self::RuleEmpty => "rule_empty",
            Self::RuleDaysInvalid => "rule_days_invalid",
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::NameMissing => "The name is missing",
            Self::TextTooLong => "The text is too long (at most 254 characters)",
            Self::AmountInvalid => "The amount is not valid",
            Self::CurrencyInvalid => "The currency must be a three-letter code, like EUR",
            Self::IbanInvalid => "The IBAN is not valid",
            Self::DateInvalid => "The date must be between 1970 and 2199",
            Self::DueDayInvalid => "The due day must be between 1 and 31",
            Self::ClosingDayInvalid => "The closing day must be between 1 and 31",
            Self::RepeatInvalid => {
                "How often it repeats must be up to 120 months or 104 weeks, with its date"
            }
            Self::RuleInvalid => {
                "A rule needs either an IBAN or at least 3 letters of the description"
            }
            Self::RuleEmpty => "A rule needs a condition",
            Self::RuleDaysInvalid => "The days of the month must be between 1 and 31",
        }
    }
}

/// A trimmed name that says something.
pub fn name(value: &str) -> Result<String, Invalid> {
    optional_text(Some(value))?.ok_or(Invalid::NameMissing)
}

/// A trimmed text, or `None` when there is nothing in it.
pub fn optional_text(value: Option<&str>) -> Result<Option<String>, Invalid> {
    let value = value.unwrap_or_default().trim();
    if value.chars().count() > TEXT_MAX_CHARS {
        return Err(Invalid::TextTooLong);
    }
    Ok((!value.is_empty()).then(|| value.to_owned()))
}

/// An ISO 4217 code, in capitals.
pub fn currency(value: &str) -> Result<String, Invalid> {
    let code = value.trim().to_ascii_uppercase();
    if code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_uppercase()) {
        Ok(code)
    } else {
        Err(Invalid::CurrencyInvalid)
    }
}

/// An IBAN without its spaces, in capitals: a country, two digits, and up to 30
/// letters and digits. `None` when there is nothing in it.
pub fn iban(value: Option<&str>) -> Result<Option<String>, Invalid> {
    let iban: String = value
        .unwrap_or_default()
        .split_whitespace()
        .collect::<String>()
        .to_ascii_uppercase();
    if iban.is_empty() {
        return Ok(None);
    }
    let bytes = iban.as_bytes();
    if (15..=34).contains(&bytes.len())
        && bytes[..2].iter().all(u8::is_ascii_uppercase)
        && bytes[2..4].iter().all(u8::is_ascii_digit)
        && bytes.iter().all(u8::is_ascii_alphanumeric)
    {
        Ok(Some(iban))
    } else {
        Err(Invalid::IbanInvalid)
    }
}

/// What a transaction moved: in or out, never nothing.
pub fn moved(amount_minor: i64) -> Result<i64, Invalid> {
    if amount_minor != 0 && amount_minor.unsigned_abs() <= AMOUNT_MAX_MINOR.unsigned_abs() {
        Ok(amount_minor)
    } else {
        Err(Invalid::AmountInvalid)
    }
}

/// What a plan item expects, or a part of a result: never below zero.
pub fn planned(amount_minor: i64) -> Result<i64, Invalid> {
    if (0..=AMOUNT_MAX_MINOR).contains(&amount_minor) {
        Ok(amount_minor)
    } else {
        Err(Invalid::AmountInvalid)
    }
}

/// What an account holds: below zero when it is overdrawn.
pub fn balance(amount_minor: i64) -> Result<i64, Invalid> {
    if amount_minor == 0 {
        Ok(0)
    } else {
        moved(amount_minor)
    }
}

pub fn date(value: NaiveDate) -> Result<NaiveDate, Invalid> {
    if (1970..2200).contains(&value.year()) {
        Ok(value)
    } else {
        Err(Invalid::DateInvalid)
    }
}

/// How often a plan item comes, and the date that goes with it.
pub fn rhythm(value: Rhythm, kind: PlanItemType) -> Result<Rhythm, Invalid> {
    if !value.pace.is_valid() || (value.spread && !value.pace.may_spread(kind)) {
        return Err(Invalid::RepeatInvalid);
    }
    date(value.on)?;
    Ok(value)
}

pub fn due_day(value: Option<u32>) -> Result<Option<u32>, Invalid> {
    match value {
        Some(day) if !(1..=31).contains(&day) => Err(Invalid::DueDayInvalid),
        _ => Ok(value),
    }
}

pub fn closing_day(value: Option<u32>) -> Result<Option<u32>, Invalid> {
    due_day(value).map_err(|_| Invalid::ClosingDayInvalid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_iban_is_kept_without_spaces() {
        assert_eq!(
            iban(Some("pt50 0000 0000 0000 0000 0015 4")),
            Ok(Some("PT50000000000000000000154".to_owned()))
        );
        assert_eq!(iban(None), Ok(None));
        assert_eq!(iban(Some("  ")), Ok(None));
        for wrong in [
            "PT50",
            "5000PT0000000000000000154",
            "PT50-0000-0000-0000-0000",
            "PT5é0000000000000000154",
        ] {
            assert_eq!(iban(Some(wrong)), Err(Invalid::IbanInvalid), "{wrong}");
        }
    }

    #[test]
    fn text_is_trimmed_and_bounded() {
        assert_eq!(name("  Rent "), Ok("Rent".to_owned()));
        assert_eq!(name("  "), Err(Invalid::NameMissing));
        assert_eq!(name(&"é".repeat(254)).unwrap().chars().count(), 254);
        assert_eq!(name(&"é".repeat(255)), Err(Invalid::TextTooLong));
        assert_eq!(optional_text(Some(" ")), Ok(None));
        assert_eq!(optional_text(None), Ok(None));
    }

    #[test]
    fn amounts_are_never_absurd() {
        assert_eq!(moved(-1), Ok(-1));
        assert_eq!(moved(0), Err(Invalid::AmountInvalid));
        assert_eq!(moved(i64::MIN), Err(Invalid::AmountInvalid));
        assert_eq!(balance(0), Ok(0));
        assert_eq!(balance(-5), Ok(-5));
        assert_eq!(balance(i64::MAX), Err(Invalid::AmountInvalid));
        assert_eq!(planned(0), Ok(0));
        assert_eq!(planned(-1), Err(Invalid::AmountInvalid));
        assert_eq!(planned(i64::MAX), Err(Invalid::AmountInvalid));
    }

    #[test]
    fn currencies_dates_and_days() {
        assert_eq!(currency(" eur"), Ok("EUR".to_owned()));
        assert_eq!(currency("€"), Err(Invalid::CurrencyInvalid));
        assert!(date("1969-12-31".parse().unwrap()).is_err());
        assert!(date("2026-12-18".parse().unwrap()).is_ok());
        assert_eq!(due_day(Some(32)), Err(Invalid::DueDayInvalid));
        assert_eq!(due_day(None), Ok(None));
        assert_eq!(closing_day(Some(0)), Err(Invalid::ClosingDayInvalid));
        assert_eq!(closing_day(Some(31)), Ok(Some(31)));
    }

    #[test]
    fn money_into_savings_or_investments_is_saving() {
        assert!(AccountKind::Savings.holds_savings());
        assert!(AccountKind::Investment.holds_savings());
        assert!(!AccountKind::Checking.holds_savings());
        assert!(!AccountKind::CreditCard.holds_savings());
        assert!(!AccountKind::MealCard.holds_savings());
        for kind in AccountKind::ALL {
            assert_eq!(AccountKind::parse(kind.as_str()), Some(kind));
        }
    }
}
