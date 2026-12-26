//! Card purchases paid in instalments (docs/spec/07-credit-cards.md).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// A purchase paid in instalments, with all of them. Only what the user said is
/// stored; the rest is worked out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct InstalmentPlan {
    pub id: Uuid,
    /// The card.
    pub account_id: Uuid,
    /// The whole purchase, or the newest line seen when the bank writes one for
    /// each instalment.
    pub transaction_id: Uuid,
    pub name: String,
    /// The day of the whole purchase and what it cost; null when the bank writes
    /// a line for each instalment.
    #[ts(type = "string | null")]
    pub bought_on: Option<NaiveDate>,
    #[ts(type = "number | null")]
    pub purchase_minor: Option<i64>,
    /// What is paid in the end.
    #[ts(type = "number")]
    pub total_minor: i64,
    /// Set when each month asks for the same, with this inside; null is equal
    /// parts.
    pub interest: Option<InstalmentInterest>,
    /// In order: there are as many as the purchase was split in.
    pub instalments: Vec<Instalment>,
    pub ended: Option<InstalmentsEnd>,
    /// The day the user said so.
    #[ts(type = "string")]
    pub made_on: NaiveDate,
}

/// What the bank charges for a purchase paid in instalments, in thousandths of a
/// percent: 9.9% is 9900.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct InstalmentInterest {
    /// Of a year, before the tax.
    pub rate_millipct: u32,
    /// The tax on that interest.
    pub tax_millipct: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Instalment {
    /// From 1.
    pub number: u32,
    /// The statement that bills it, by its month.
    #[ts(type = "string")]
    pub month: NaiveDate,
    /// The day it counts on: the closing date of that statement, or the day of
    /// the bank's line.
    #[ts(type = "string")]
    pub on: NaiveDate,
    /// Above zero.
    #[ts(type = "number")]
    pub amount_minor: i64,
    pub state: InstalmentState,
    /// The bank's own line of it.
    pub transaction_id: Option<Uuid>,
    /// What of it pays the purchase: all of it but the charges.
    #[ts(type = "number")]
    pub capital_minor: i64,
    /// The user said what its capital is.
    pub by_hand: bool,
    /// The interest and the tax inside it, when the plan has them.
    pub charges: Option<InstalmentCharges>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct InstalmentCharges {
    pub interest: InstalmentCharge,
    /// The tax on that interest.
    pub tax: InstalmentCharge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct InstalmentCharge {
    #[ts(type = "number")]
    pub amount_minor: i64,
    /// The bank's line of it, which is then on no statement of its own; null
    /// while it is worked out.
    pub transaction_id: Option<Uuid>,
    /// The user said which line it is.
    pub by_hand: bool,
}

/// Body of `PUT /api/instalments/{id}/{number}`: all that the user says of one
/// instalment. What is null is worked out again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct InstalmentCorrection {
    #[ts(type = "number | null")]
    pub capital_minor: Option<i64>,
    /// The bank's line of its interest.
    pub interest_transaction_id: Option<Uuid>,
    /// The bank's line of the tax on that interest.
    pub tax_transaction_id: Option<Uuid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum InstalmentState {
    /// Billed before the history starts.
    Unseen,
    Billed,
    /// On the open statement.
    Open,
    /// Committed.
    ToCome,
    /// The plan ended before it.
    Dropped,
}

/// Body of `PUT /api/instalments/{id}/end`: what was left is all on this
/// statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct InstalmentsEnd {
    /// The statement, by its month.
    #[ts(type = "string")]
    pub month: NaiveDate,
    pub why: InstalmentsEndReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum InstalmentsEndReason {
    PaidOff,
    Refunded,
}

/// Answer of `GET /api/instalments`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct InstalmentPlans {
    pub plans: Vec<InstalmentPlan>,
    /// The lines that read like instalments and the user said are not.
    pub declined: Vec<DeclinedInstalment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct DeclinedInstalment {
    pub transaction_id: Uuid,
    pub number: u32,
    pub count: u32,
}

/// Body of `POST /api/instalments` and of its preview: a purchase booked whole is
/// paid in instalments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct NewInstalments {
    pub transaction_id: Uuid,
    /// 2 to 99.
    pub count: u32,
    /// The first statement that bills one, by its month; null is the one the
    /// purchase was made in.
    #[ts(type = "string | null")]
    pub first_statement: Option<NaiveDate>,
    /// What is paid in the end, when it is more than the purchase. Only in equal
    /// parts: with `interest` it is worked out.
    #[ts(type = "number | null")]
    pub total_minor: Option<i64>,
    /// Each month asks for the same, with this inside; null is equal parts.
    #[serde(default)]
    pub interest: Option<InstalmentInterest>,
}

/// Answer of `POST /api/instalments/preview`. Nothing is saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct InstalmentsPreview {
    /// The statements that may bill the first one.
    pub first_statements: Vec<FirstStatement>,
    pub instalments: Vec<Instalment>,
    #[ts(type = "number")]
    pub total_minor: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct FirstStatement {
    #[ts(type = "string")]
    pub month: NaiveDate,
    #[ts(type = "string")]
    pub closes_on: NaiveDate,
}

/// Which instalment a line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct InstalmentOf {
    pub plan_id: Uuid,
    pub number: u32,
    pub count: u32,
}

/// An instalment that counts on the Fixed line of a month, billed or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct MonthInstalment {
    pub plan_id: Uuid,
    /// The whole purchase, or the newest line seen.
    pub transaction_id: Uuid,
    pub name: String,
    /// The card's name.
    pub account: String,
    pub number: u32,
    /// The statement that bills it, by its month.
    #[ts(type = "string")]
    pub month: NaiveDate,
    #[ts(type = "string")]
    pub on: NaiveDate,
    /// Above zero.
    #[ts(type = "number")]
    pub amount_minor: i64,
    /// How the whole plan stands, one for each instalment.
    pub states: Vec<InstalmentState>,
}

/// What the next month has committed already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CommittedNext {
    /// How many instalments.
    pub count: u32,
    #[ts(type = "number")]
    pub amount_minor: i64,
}
