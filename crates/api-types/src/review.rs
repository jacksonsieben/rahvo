//! The review queue and the rules its answers make (spec 03).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::{
    category::MoneySide,
    instalment::Instalment,
    month::{NewAccount, NewPlanItem, Repeat, Window},
};

/// A transaction as a question shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ReviewTransaction {
    pub id: Uuid,
    pub account_id: Uuid,
    #[ts(type = "string")]
    pub booked_on: NaiveDate,
    /// Negative is money out.
    #[ts(type = "number")]
    pub amount_minor: i64,
    pub currency: String,
    pub description: String,
    pub counterparty_name: Option<String>,
    pub counterparty_iban: Option<String>,
}

/// The two sides of a transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct TransferPair {
    pub debit_transaction_id: Uuid,
    pub credit_transaction_id: Uuid,
}

/// What speaks for two transactions being one movement, or against it
/// (`other_iban`). A question leaves out the same amount and the days between
/// them, which it always shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum TransferSignal {
    SameAmount,
    DaysApart,
    /// The amounts are in two currencies, and one is worth the other.
    Converted,
    /// The debit has the IBAN of the credit's account.
    DebitIban,
    /// The credit has the IBAN of the debit's account.
    CreditIban,
    /// The debit has an IBAN that is none of the user's.
    OtherIban,
    Reference,
    OwnName,
    Wording,
    /// The debit left the account that usually pays the card.
    PaysCard,
    /// The amount is what the card's last closed statement asks for.
    StatementTotal,
}

/// What a pair question can be answered with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct PairChoice {
    /// More than one when they are so alike that one answer covers them all:
    /// `debit` and `credit` are the first one's.
    pub pairs: Vec<TransferPair>,
    pub debit: ReviewTransaction,
    pub credit: ReviewTransaction,
    pub confidence_pct: u32,
    pub days_apart: u32,
    pub signals: Vec<TransferSignal>,
    /// The rule that saves asking again; null when nothing tells the next one
    /// apart, or there is a rule about it already.
    pub rule: Option<NewRule>,
}

/// An item of `GET /api/review`, the newest money first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "question", rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum ReviewQuestion {
    /// Is it a transfer?
    Pair {
        /// Another choice fits about as well as the first.
        ambiguous: bool,
        /// The likeliest first.
        choices: Vec<PairChoice>,
        /// The pairs a "no" is about, for `not_pair`.
        none: Vec<TransferPair>,
    },
    /// The money left for this account and never showed up there.
    NotArrived {
        debit: ReviewTransaction,
        account_id: Uuid,
        /// What arrived there and may be it.
        credits: Vec<ReviewTransaction>,
    },
    /// Money sent in the user's name to an IBAN that is no account of theirs
    /// Rahvo knows.
    OwnAccount {
        iban: String,
        /// The newest first.
        debits: Vec<ReviewTransaction>,
    },
    /// Money out that reads like the payment of a credit card kept by hand, where
    /// it never shows.
    CardPayment {
        /// The newest first, all to the same payee.
        debits: Vec<ReviewTransaction>,
        /// The cards it may have paid, the likeliest first.
        account_ids: Vec<Uuid>,
        /// The rule that saves asking again, to the first of the cards; null when
        /// nothing tells the next one apart.
        rule: Option<NewRule>,
    },
    /// A line of a card reads like one of several instalments.
    Instalments {
        /// The newest one seen.
        transaction: ReviewTransaction,
        /// Without the "02/04".
        name: String,
        number: u32,
        /// All of them, the ones to come at the same amount.
        instalments: Vec<Instalment>,
        #[ts(type = "number")]
        total_minor: i64,
    },
    /// Payments that repeat and are in no plan item: add one?
    PlanItem {
        /// The newest first, all to the same payee.
        payments: Vec<ReviewTransaction>,
        /// Whom they are to, or what their description says.
        name: String,
        /// Of the newest one, above zero.
        #[ts(type = "number")]
        amount_minor: i64,
        /// How often they come; null for every month.
        repeat: Option<Repeat>,
        /// The day of the month, when they come every month.
        due_day: Option<u32>,
        /// When the next one is expected.
        next: Window,
    },
}

/// Body of `POST /api/review/answers`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "answer", rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum ReviewAnswer {
    /// These are transfers.
    Pair {
        pairs: Vec<TransferPair>,
        rule: Option<NewRule>,
    },
    /// These are none.
    NotPair {
        pairs: Vec<TransferPair>,
        rule: Option<NewRule>,
    },
    /// The money that didn't arrive went somewhere else: it is an expense.
    Elsewhere {
        transaction_id: Uuid,
        account_id: Uuid,
    },
    /// Ask about it again in some days.
    Wait {
        transaction_id: Uuid,
    },
    /// The IBAN is an account of the user's: this one, kept by hand.
    OwnAccount {
        account: NewAccount,
    },
    NotOwnAccount {
        iban: String,
    },
    /// These paid this credit card.
    CardPayment {
        transaction_ids: Vec<Uuid>,
        account_id: Uuid,
        rule: Option<NewRule>,
    },
    /// These paid no credit card of the user's: they are expenses.
    NotCardPayment {
        transaction_ids: Vec<Uuid>,
        rule: Option<NewRule>,
    },
    /// The line is an instalment, and so are the others of its purchase.
    Instalments {
        transaction_id: Uuid,
    },
    NotInstalments {
        transaction_id: Uuid,
    },
    /// The payments that repeat, this one among them, are of this new plan item:
    /// a fixed one or an envelope.
    PlanItem {
        transaction_id: Uuid,
        item: NewPlanItem,
    },
    /// The payments that repeat, this one among them, are no plan item: what is
    /// paid to the same payee is not suggested again.
    NotPlanItem {
        transaction_id: Uuid,
    },
    /// Of any transaction, asked about or not: it is money between it and this
    /// account of the user's. Rahvo looks for the other side there.
    Transfer {
        transaction_id: Uuid,
        account_id: Uuid,
        rule: Option<NewRule>,
        /// The pairs a question offered it in, which it is not: a "no" to each,
        /// so they are not asked again. Each has the transaction on one side;
        /// one whose other side is in `account_id` is left alone.
        #[serde(default)]
        not_pairs: Vec<TransferPair>,
    },
}

/// Answer of `POST /api/review/answers`: what it wrote. It is also the body of
/// `POST /api/review/undo`, which takes all of it back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Answered {
    pub transfer_ids: Vec<Uuid>,
    /// Also listed by `GET /api/transfers/rejected`.
    pub rejection_ids: Vec<Uuid>,
    pub rule_id: Option<Uuid>,
    pub account_id: Option<Uuid>,
    pub waiting_transaction_id: Option<Uuid>,
    #[serde(default)]
    pub instalment_plan_id: Option<Uuid>,
    /// The line said to be no instalment.
    #[serde(default)]
    pub declined_instalment_id: Option<Uuid>,
    /// The plan item added for payments that repeat…
    #[serde(default)]
    pub plan_item_id: Option<Uuid>,
    /// …and the payments linked to it.
    #[serde(default)]
    pub planned_transaction_ids: Vec<Uuid>,
    /// The payee whose payments were said to be no plan item.
    #[serde(default)]
    pub declined_recurring_id: Option<Uuid>,
}

/// Body of `POST /api/rules` and `PUT /api/rules/{id}`: about money out of an
/// account, or into it, known by exactly one of the IBAN on the other side and its
/// description.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct NewRule {
    pub account_id: Uuid,
    /// Which way the money goes, as `account_id` sees it. Out, when left out.
    #[serde(default = "out")]
    pub way: MoneySide,
    pub counterparty_iban: Option<String>,
    /// These words, one after the other, whatever their case and accents. A `*`
    /// stands for anything.
    pub description: Option<String>,
    /// It is a transfer to this account, or from it when the money comes in; null:
    /// it is never a transfer.
    pub to_account_id: Option<Uuid>,
}

fn out() -> MoneySide {
    MoneySide::Out
}

/// An item of `GET /api/rules`, in the order they apply: the first that fits a
/// transaction decides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Rule {
    pub id: Uuid,
    pub account_id: Uuid,
    pub way: MoneySide,
    pub counterparty_iban: Option<String>,
    pub description: Option<String>,
    pub to_account_id: Option<Uuid>,
    /// How many transfers it matched.
    pub transfers: u32,
}
