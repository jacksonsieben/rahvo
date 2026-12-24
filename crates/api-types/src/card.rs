//! Credit cards and their statements (docs/spec/07-credit-cards.md).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::instalment::{InstalmentOf, InstalmentPlan};

/// What a credit card account has besides what every account does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CardAccount {
    /// The last four digits of its number, when the bank gives it.
    pub number_end: Option<String>,
    pub settings: CardSettings,
}

/// What the user says about a card: the body of `PUT /api/cards/{id}`. Changing
/// it changes nothing in the record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CardSettings {
    /// Only shown, never counted.
    #[ts(type = "number | null")]
    pub credit_limit_minor: Option<i64>,
    /// 1 to 31; a short month uses its last day. Without it and the due day the
    /// card has no statements.
    pub closing_day: Option<u32>,
    pub due_day: Option<u32>,
    /// The account that usually pays it.
    pub pays_from: Option<Uuid>,
    #[serde(default)]
    pub entry: CardEntry,
    /// What it is worth, in percent, that money left the account that usually pays
    /// the card, when Rahvo looks for the payment of a statement.
    #[serde(default = "signal_pct")]
    #[ts(optional, as = "Option<u32>")]
    pub payer_signal_pct: u32,
    /// The same, that the amount is a statement's total.
    #[serde(default = "signal_pct")]
    #[ts(optional, as = "Option<u32>")]
    pub total_signal_pct: u32,
}

/// What each card signal is worth until the user changes it.
fn signal_pct() -> u32 {
    20
}

/// How a card kept by hand is written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum CardEntry {
    /// Each purchase.
    #[default]
    Purchases,
    /// Each statement as one transaction: its total, on its closing day.
    Statements,
}

/// Where a statement stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum StatementStatus {
    Open,
    /// Closed, not paid yet.
    Due,
    PartlyPaid,
    Paid,
    /// Its due day passed with nothing paid.
    Overdue,
}

/// A card's statement: worked out, never stored. Its amounts are what is owed,
/// so above zero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Statement {
    /// The month it is named after, by its 1st day. It says which one it is.
    #[ts(type = "string")]
    pub month: NaiveDate,
    #[ts(type = "string")]
    pub from: NaiveDate,
    /// The last day whose purchases are on it.
    #[ts(type = "string")]
    pub closes_on: NaiveDate,
    /// Differs from `closes_on` when the user moved it.
    #[ts(type = "string")]
    pub usually_closes_on: NaiveDate,
    #[ts(type = "string")]
    pub due_on: NaiveDate,
    pub status: StatementStatus,
    pub purchases: u32,
    #[ts(type = "number")]
    pub purchases_minor: i64,
    /// What it bills of purchases paid in instalments.
    pub instalments: u32,
    #[ts(type = "number")]
    pub instalments_minor: i64,
    #[ts(type = "number")]
    pub refunds_minor: i64,
    /// Left unpaid from the statement before. Below zero: that one was paid too
    /// much.
    #[ts(type = "number")]
    pub carried_minor: i64,
    #[ts(type = "number")]
    pub total_minor: i64,
    #[ts(type = "number")]
    pub paid_minor: i64,
    /// Below zero when it was paid too much.
    #[ts(type = "number")]
    pub left_minor: i64,
    /// Paid in part and past its due day: what is left goes on to the next one,
    /// at interest.
    pub rolls_over: bool,
}

/// An item of `GET /api/cards`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CardSummary {
    pub account_id: Uuid,
    /// The one to look at: the last closed one until it is paid, then the open
    /// one. Null until the card has its closing and due days.
    pub statement: Option<Statement>,
}

/// Body of `GET /api/cards/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CardView {
    pub account_id: Uuid,
    /// The one asked for, or the one to look at. Null until the card has its
    /// closing and due days.
    pub shown: Option<StatementDetail>,
    /// All of them, newest first.
    pub statements: Vec<Statement>,
    /// Its purchases paid in instalments, the newest first.
    pub instalments: Vec<InstalmentPlan>,
}

/// A statement and what is behind it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct StatementDetail {
    pub statement: Statement,
    /// What the bank says it is, when it does.
    #[ts(type = "number | null")]
    pub bank_total_minor: Option<i64>,
    /// Its purchases, instalments and refunds, newest first.
    pub lines: Vec<StatementLine>,
    /// What paid it, newest first.
    pub payments: Vec<StatementLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct StatementLine {
    /// The transaction: of the card, or the payment of the account that paid it.
    pub id: Uuid,
    pub name: String,
    /// The day of the purchase, or the one an instalment is billed on.
    #[ts(type = "string")]
    pub on: NaiveDate,
    #[ts(type = "string")]
    pub booked_on: NaiveDate,
    /// Negative is a purchase.
    #[ts(type = "number")]
    pub amount_minor: i64,
    /// The plan item it counts against in the month.
    pub plan_item_id: Option<Uuid>,
    /// Set when the line is one instalment; `id` is then the whole purchase, or
    /// the bank's line of it.
    pub instalment: Option<InstalmentOf>,
}

/// Body of `PUT /api/cards/{id}/closings/{month}` and of its preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ClosingDate {
    #[ts(type = "string")]
    pub closes_on: NaiveDate,
}

/// What moving a closing date would change. Nothing in the month: a purchase
/// counts on the day it was made, whatever statement it is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ClosingPreview {
    pub before: Statement,
    pub after: Statement,
    #[ts(type = "number | null")]
    pub bank_total_minor: Option<i64>,
    /// The transactions that come onto this statement.
    pub joined: Vec<StatementLine>,
    /// The ones that leave it.
    pub left: Vec<StatementLine>,
}

/// A card the month points out: what is owed on it already counted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CardSignal {
    pub account_id: Uuid,
    /// The account's name.
    pub name: String,
    pub statement: Statement,
}
