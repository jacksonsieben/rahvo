//! What an investment account holds and what moved in it
//! (docs/spec/08-investments.md). Amounts are integers in minor units (cents) of
//! the account's currency. Quantities and prices are decimal strings, as Trading
//! 212 gives them; a price is in its instrument's currency.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Body of `GET /api/investments/{account}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct InvestmentAccount {
    pub account_id: Uuid,
    pub currency: String,
    /// Null until the first sync read it.
    pub worth: Option<Worth>,
    /// Null until the cash was first checked.
    pub cash_check: Option<CashCheck>,
    /// All the deposits, and what came from other accounts at Trading 212.
    #[ts(type = "number")]
    pub put_in_minor: i64,
    /// All the withdrawals, and what went to other accounts there, positive.
    #[ts(type = "number")]
    pub taken_out_minor: i64,
    /// The first movement.
    #[ts(type = "string | null")]
    pub history_start: Option<NaiveDate>,
    /// A point a week, oldest first, at most a year; the last one is today.
    pub over_time: Vec<WorthPoint>,
    /// The most valuable first.
    pub holdings: Vec<Holding>,
    /// The cash movements of the last month that has one, newest first.
    pub movements: Vec<InvestmentMovement>,
}

/// What an account was worth when it was last read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Worth {
    #[ts(type = "string")]
    pub read_at: DateTime<Utc>,
    #[ts(type = "number")]
    pub total_minor: i64,
    #[ts(type = "number")]
    pub cash_minor: i64,
    #[ts(type = "number")]
    pub invested_minor: i64,
    /// What it paid for the holdings it has.
    #[ts(type = "number")]
    pub cost_minor: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct WorthPoint {
    #[ts(type = "string")]
    pub on: NaiveDate,
    /// Null for a week in which nothing was read.
    #[ts(type = "number | null")]
    pub worth_minor: Option<i64>,
    /// Put in until then, minus taken out.
    #[ts(type = "number")]
    pub put_in_minor: i64,
}

/// Trading 212's cash against what the movements add up to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CashCheck {
    #[ts(type = "string")]
    pub checked_at: DateTime<Utc>,
    /// The cash Trading 212 gave then.
    #[ts(type = "number")]
    pub reported_minor: i64,
    /// That minus what Rahvo adds up: zero matches.
    #[ts(type = "number")]
    pub off_minor: i64,
    /// When it is off: the last cash that matched, where the adding up starts.
    pub matched: Option<MatchedCash>,
    /// When it is off: what moved the cash since then, oldest first.
    pub since: Vec<CashChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct MatchedCash {
    #[ts(type = "string")]
    pub at: DateTime<Utc>,
    #[ts(type = "number")]
    pub cash_minor: i64,
}

/// A cash movement, a buy or a sell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CashChange {
    #[ts(type = "string")]
    pub at: DateTime<Utc>,
    pub kind: MovementKind,
    /// The instrument, for a dividend, a buy and a sell.
    pub name: Option<String>,
    #[ts(type = "number")]
    pub amount_minor: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum MovementKind {
    Deposit,
    Withdrawal,
    /// To or from another account at Trading 212.
    Transfer,
    Fee,
    /// On the cash.
    Interest,
    /// On the shares lent.
    LendingInterest,
    Dividend,
    Buy,
    Sell,
    /// Written by hand, before the account was connected.
    Other,
}

/// A holding, in the last reading of the values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Holding {
    /// Trading 212's own (`AAPL_US_EQ`): what the holding is asked for by.
    pub ticker: String,
    /// What people call it (`AAPL`).
    pub symbol: String,
    pub isin: Option<String>,
    pub name: String,
    pub quantity: String,
    pub price: String,
    /// The currency of the price.
    pub price_currency: String,
    #[ts(type = "number")]
    pub value_minor: i64,
    #[ts(type = "number")]
    pub cost_minor: i64,
    /// Null when its first buy isn't known.
    #[ts(type = "string | null")]
    pub held_since: Option<NaiveDate>,
}

/// Body of `GET /api/investments/{account}/holdings/{ticker}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct HoldingHistory {
    /// Newest first.
    pub fills: Vec<Fill>,
    /// Newest first.
    pub dividends: Vec<InvestmentMovement>,
}

/// A buy or a sell: no transaction, and never in the month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Fill {
    pub id: Uuid,
    #[ts(type = "string")]
    pub at: DateTime<Utc>,
    /// `buy` or `sell`.
    pub side: MovementKind,
    /// A split or another corporate action, not a trade: it moved no cash.
    pub corporate: bool,
    pub quantity: String,
    pub price: String,
    pub price_currency: Option<String>,
    /// What it did to the cash, with the fees in it: negative is money out.
    #[ts(type = "number")]
    pub amount_minor: i64,
    /// What changing currency cost, inside the amount.
    #[ts(type = "number")]
    pub fx_fee_minor: i64,
    /// The other taxes and fees inside the amount.
    #[ts(type = "number")]
    pub other_fees_minor: i64,
}

/// A movement of an account's cash that is one of its transactions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct InvestmentMovement {
    /// The transaction's.
    pub id: Uuid,
    pub kind: MovementKind,
    #[ts(type = "string")]
    pub booked_on: NaiveDate,
    /// Negative is money out.
    #[ts(type = "number")]
    pub amount_minor: i64,
    /// The instrument that paid it, or what was written by hand.
    pub name: Option<String>,
    /// How many shares a dividend was paid on.
    pub quantity: Option<String>,
    pub counts: MovementCounts,
    /// The name of the account on the other side of the transfer.
    pub other_account: Option<String>,
}

/// What a movement is for the month.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum MovementCounts {
    /// Put aside: on the Saving line, where it left.
    Saving,
    /// Off the Saving line.
    TakenFromSavings,
    /// Between the user's accounts, counted nowhere.
    Transfer,
    /// It stays in the account: a dividend, interest, a fee.
    Inside,
    /// Money in or out whose other side isn't known yet.
    Unmatched,
}

/// Body of `GET /api/investments/{account}/dividends?year=`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct DividendYear {
    pub year: i32,
    /// The years something was received in, newest first, `year` included.
    pub years: Vec<i32>,
    pub currency: String,
    /// Dividends and interest.
    #[ts(type = "number")]
    pub total_minor: i64,
    /// The largest first.
    pub holdings: Vec<HoldingDividends>,
    /// On the cash and on the shares lent.
    #[ts(type = "number")]
    pub interest_minor: i64,
    /// Every payment, newest first.
    pub payments: Vec<InvestmentMovement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct HoldingDividends {
    pub name: String,
    /// `AAPL`; null when Trading 212 gave none.
    pub symbol: Option<String>,
    pub payments: u32,
    #[ts(type = "number")]
    pub amount_minor: i64,
}
