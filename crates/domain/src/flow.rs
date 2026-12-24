//! What a transaction is (spec 01, "Flow").

use serde::{Deserialize, Serialize};

use crate::record::AccountKind;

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

    /// What a transaction on an account of this kind is until a rule or the user
    /// says otherwise: money in is income, money out is an expense. Money in on
    /// a credit card is a refund: an expense that lowers what was spent.
    pub fn by_default(on: AccountKind, amount_minor: i64) -> Self {
        if amount_minor < 0 || on == AccountKind::CreditCard {
            Self::Expense
        } else {
            Self::Income
        }
    }

    /// What a transaction is, from what the user or a rule said it is and, when
    /// it is a side of a transfer that counts, the kind of account the money went
    /// into. A transfer into savings is a saving, and so is one that pays a saving
    /// of the plan (`saves`), wherever that money is kept. A transfer to a credit
    /// card pays a debt: it is never a saving.
    pub fn of(
        on: AccountKind,
        stated: Option<Self>,
        into: Option<AccountKind>,
        saves: bool,
        amount_minor: i64,
    ) -> Self {
        match (stated, into) {
            (None | Some(Self::Transfer), Some(kind)) if kind.holds_savings() => Self::Saving,
            (None, Some(AccountKind::CreditCard)) => Self::Transfer,
            (None, Some(_)) if saves => Self::Saving,
            (None, Some(_)) => Self::Transfer,
            (Some(flow), _) => flow,
            (None, None) => Self::by_default(on, amount_minor),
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
    use crate::record::AccountKind::{Checking, CreditCard, Investment, Savings};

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
        assert_eq!(Flow::by_default(Checking, -1), Expense);
        assert_eq!(Flow::by_default(Checking, 1), Income);
    }

    #[test]
    fn money_in_on_a_credit_card_is_a_refund() {
        assert_eq!(Flow::by_default(CreditCard, 1), Expense);
        assert_eq!(Flow::by_default(CreditCard, -1), Expense);
        let of = |stated, into, saves| Flow::of(CreditCard, stated, into, saves, 1);
        assert_eq!(of(None, None, false), Expense);
        assert_eq!(of(Some(Income), None, false), Income);
        assert_eq!(of(Some(Transfer), None, false), Transfer);
        // The statement's payment, whatever it was linked to.
        assert_eq!(of(None, Some(CreditCard), false), Transfer);
        assert_eq!(
            Flow::of(Checking, None, Some(CreditCard), true, -1),
            Transfer
        );
    }

    #[test]
    fn a_transfer_into_savings_is_a_saving() {
        let of = |stated, into, amount| Flow::of(Checking, stated, into, false, amount);
        assert_eq!(of(None, Some(Checking), -1), Transfer);
        assert_eq!(of(None, Some(Savings), -1), Saving);
        assert_eq!(of(Some(Transfer), Some(Investment), 1), Saving);
        assert_eq!(of(Some(Transfer), None, 1), Transfer);
        // The plan's saving, kept in a checking account.
        assert_eq!(Flow::of(Checking, None, Some(Checking), true, -1), Saving);
        assert_eq!(Flow::of(Checking, None, None, true, -1), Expense);
        // What was said wins, and nothing said is the default.
        assert_eq!(of(Some(Expense), Some(Savings), -1), Expense);
        assert_eq!(of(None, None, 1), Income);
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
