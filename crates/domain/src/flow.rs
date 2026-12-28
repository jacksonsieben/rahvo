//! What a transaction is (spec 01, "Flow").

use serde::{Deserialize, Serialize};

use crate::record::AccountKind;

/// One side of a transfer: what the month needs to know of the account there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub kind: AccountKind,
    /// Whether it counts in the month.
    pub tracked: bool,
}

impl Place {
    /// Whether money moved into it is saving. Into an untracked investment
    /// account it only moves between your own accounts (spec 08, decision 10).
    pub fn takes_savings(self) -> bool {
        self.kind.holds_savings() && (self.tracked || self.kind != AccountKind::Investment)
    }
}

/// Whether a transfer takes money out of savings: out of an account that money
/// put into is saving ([`Place::takes_savings`]) and into a tracked one you
/// spend from. The mirror of a saving, so what comes back from a savings
/// account offsets what went in, and what was in it before Rahvo's history
/// raises the month it pays for. Into other savings it stays saved (spec 08,
/// decision 2).
pub fn takes_from_savings(from: Place, into: Place) -> bool {
    from.takes_savings() && into.tracked && !into.kind.holds_savings()
}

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
    /// A transfer into a `savings` or `investment` account ([`Place::takes_savings`]). Derived, not set by hand.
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
    /// it is a side of a transfer that counts, the account the money went into. A
    /// transfer into savings is a saving, and so is one that pays a saving of the
    /// plan (`saves`), wherever that money is kept. A transfer to a credit card
    /// pays a debt: it is never a saving.
    pub fn of(
        on: AccountKind,
        stated: Option<Self>,
        into: Option<Place>,
        saves: bool,
        amount_minor: i64,
    ) -> Self {
        match (stated, into) {
            (None | Some(Self::Transfer), Some(place)) if place.takes_savings() => Self::Saving,
            (None, Some(place)) if place.kind == AccountKind::CreditCard => Self::Transfer,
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
    use super::{Place, takes_from_savings};
    use crate::record::AccountKind::{self, Checking, CreditCard, Investment, Savings};

    fn tracked(kind: AccountKind) -> Place {
        Place {
            kind,
            tracked: true,
        }
    }

    fn untracked(kind: AccountKind) -> Place {
        Place {
            kind,
            tracked: false,
        }
    }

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
        assert_eq!(of(None, Some(tracked(CreditCard)), false), Transfer);
        assert_eq!(
            Flow::of(Checking, None, Some(tracked(CreditCard)), true, -1),
            Transfer
        );
    }

    #[test]
    fn a_transfer_into_savings_is_a_saving() {
        let of = |stated, into: Option<AccountKind>, amount| {
            Flow::of(Checking, stated, into.map(tracked), false, amount)
        };
        assert_eq!(of(None, Some(Checking), -1), Transfer);
        assert_eq!(of(None, Some(Savings), -1), Saving);
        assert_eq!(of(Some(Transfer), Some(Investment), 1), Saving);
        assert_eq!(of(Some(Transfer), None, 1), Transfer);
        // The plan's saving, kept in a checking account.
        let kept_there = Some(tracked(Checking));
        assert_eq!(Flow::of(Checking, None, kept_there, true, -1), Saving);
        assert_eq!(Flow::of(Checking, None, None, true, -1), Expense);
        // What was said wins, and nothing said is the default.
        assert_eq!(of(Some(Expense), Some(Savings), -1), Expense);
        assert_eq!(of(None, None, 1), Income);
    }

    #[test]
    fn into_an_untracked_investment_account_it_only_moves() {
        let into = |kind| Some(untracked(kind));
        assert_eq!(
            Flow::of(Checking, None, into(Investment), false, -1),
            Transfer
        );
        assert_eq!(Flow::of(Checking, None, into(Savings), false, -1), Saving);
        // Linked to a saving of the plan, that is what it is.
        assert_eq!(Flow::of(Checking, None, into(Investment), true, -1), Saving);
    }

    #[test]
    fn a_withdrawal_counts_by_where_it_lands() {
        let taken = |from, into| takes_from_savings(from, into);
        assert!(taken(tracked(Investment), tracked(Checking)));
        // It pays for what was bought with the card, which counted as spent.
        assert!(taken(tracked(Investment), tracked(CreditCard)));
        // Still saved.
        assert!(!taken(tracked(Investment), tracked(Savings)));
        assert!(!taken(tracked(Investment), tracked(Investment)));
        // Out of an untracked investment it only moved, as it did going in.
        assert!(!taken(untracked(Investment), tracked(Checking)));
        assert!(!taken(tracked(Investment), untracked(Checking)));
        assert!(!taken(tracked(Checking), tracked(Checking)));
    }

    #[test]
    fn money_back_from_a_savings_account_is_taken_from_savings() {
        let taken = |from, into| takes_from_savings(from, into);
        assert!(taken(tracked(Savings), tracked(Checking)));
        assert!(taken(tracked(Savings), tracked(CreditCard)));
        // Going in it was a saving, tracked or not (an account kept by hand).
        assert!(taken(untracked(Savings), tracked(Checking)));
        // Still saved.
        assert!(!taken(tracked(Savings), tracked(Savings)));
        assert!(!taken(untracked(Savings), tracked(Investment)));
        // Into an account the month doesn't see.
        assert!(!taken(tracked(Savings), untracked(Checking)));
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
