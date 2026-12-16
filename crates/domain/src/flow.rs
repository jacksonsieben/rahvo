//! What a transaction is (spec 01, "Flow").

use serde::{Deserialize, Serialize};

/// One per transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flow {
    /// Money in from outside you.
    Income,
    /// Money out to someone else. Refunds are expenses with a positive amount.
    Expense,
    /// Between two of your accounts; neither income nor expense.
    Transfer,
    /// A transfer into a `savings` or `investment` account. Derived, not set by hand.
    Saving,
    /// Excluded from everything, by the user's choice.
    Ignored,
}

impl Flow {
    pub const ALL: [Self; 5] = [
        Self::Income,
        Self::Expense,
        Self::Transfer,
        Self::Saving,
        Self::Ignored,
    ];

    /// The value stored and sent.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Income => "income",
            Self::Expense => "expense",
            Self::Transfer => "transfer",
            Self::Saving => "saving",
            Self::Ignored => "ignored",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|flow| flow.as_str() == value)
    }

    /// What a transaction is until a rule or the user says otherwise: money in
    /// is income, money out is an expense.
    pub fn by_default(amount_minor: i64) -> Self {
        if amount_minor < 0 {
            Self::Expense
        } else {
            Self::Income
        }
    }

    /// Whether the flow moves money between your own accounts, so it is never
    /// counted as income or spending.
    pub fn is_internal(self) -> bool {
        matches!(self, Self::Transfer | Self::Saving)
    }

    /// Whether transactions of this flow count in the month at all.
    pub fn counts(self) -> bool {
        !matches!(self, Self::Ignored)
    }
}

#[cfg(test)]
mod tests {
    use super::Flow::{self, *};

    #[test]
    fn transfers_and_savings_are_internal() {
        assert!(Transfer.is_internal());
        assert!(Saving.is_internal());
        assert!(!Income.is_internal());
        assert!(!Expense.is_internal());
        assert!(!Ignored.is_internal());
    }

    #[test]
    fn only_ignored_does_not_count() {
        assert!(!Ignored.counts());
        for flow in [Income, Expense, Transfer, Saving] {
            assert!(flow.counts(), "{flow:?}");
        }
    }

    #[test]
    fn money_in_is_income_until_someone_says_otherwise() {
        assert_eq!(Flow::by_default(-1), Expense);
        assert_eq!(Flow::by_default(1), Income);
    }

    #[test]
    fn the_stored_value_is_the_serialised_one() {
        for flow in Flow::ALL {
            let json = serde_json::to_value(flow).unwrap();
            assert_eq!(json, flow.as_str());
            assert_eq!(Flow::parse(flow.as_str()), Some(flow));
        }
        assert_eq!(Flow::parse("loan"), None);
    }

    #[test]
    fn serialises_in_snake_case() {
        let json = serde_json::to_string(&[Income, Expense, Transfer, Saving, Ignored]).unwrap();
        assert_eq!(
            json,
            r#"["income","expense","transfer","saving","ignored"]"#
        );
        let back: Flow = serde_json::from_str(r#""saving""#).unwrap();
        assert_eq!(back, Saving);
    }
}
