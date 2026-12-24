//! What Trading 212 answers, as far as Rahvo reads it. Its API is in beta: what
//! may be missing is optional, and an item that doesn't fit is kept as it came.

use chrono::{DateTime, Utc};
use rahvo_domain::investment::{billionths, minor, to_minor};
use serde::Deserialize;
use serde_json::{Number, Value};

/// `GET /equity/account/summary`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// The number of the account, as the Trading 212 app shows it.
    pub id: i64,
    pub currency: String,
    pub cash: Cash,
    pub investments: Investments,
    pub total_value: Number,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cash {
    pub available_to_trade: Number,
    pub in_pies: Option<Number>,
    pub reserved_for_orders: Option<Number>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Investments {
    pub current_value: Number,
}

impl Summary {
    /// All the cash: free, in pies, and held for orders.
    pub fn cash_minor(&self) -> Option<i64> {
        let mut sum = billionths(&self.cash.available_to_trade.to_string())?;
        let others = [&self.cash.in_pies, &self.cash.reserved_for_orders];
        for part in others.into_iter().flatten() {
            sum = sum.checked_add(billionths(&part.to_string())?)?;
        }
        to_minor(sum, &self.currency)
    }

    pub fn invested_minor(&self) -> Option<i64> {
        minor(&self.investments.current_value.to_string(), &self.currency)
    }

    pub fn total_minor(&self) -> Option<i64> {
        minor(&self.total_value.to_string(), &self.currency)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Instrument {
    pub ticker: Option<String>,
    pub isin: Option<String>,
    pub name: Option<String>,
    pub currency: Option<String>,
}

/// An item of `GET /equity/positions`: one holding.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    pub instrument: Instrument,
    pub quantity: Number,
    pub current_price: Number,
    pub wallet_impact: PositionImpact,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionImpact {
    pub currency: Option<String>,
    pub current_value: Number,
    pub total_cost: Number,
}

/// An item of `GET /equity/history/transactions`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CashMovement {
    #[serde(rename = "type")]
    pub kind: String,
    pub amount: Number,
    pub currency: String,
    pub date_time: DateTime<Utc>,
    pub reference: String,
}

/// An item of `GET /equity/history/dividends`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dividend {
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// In the account's currency.
    pub amount: Number,
    pub currency: String,
    pub paid_on: DateTime<Utc>,
    pub reference: String,
    pub ticker: Option<String>,
    pub instrument: Option<Instrument>,
}

/// An item of `GET /equity/history/orders`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HistoricalOrder {
    pub order: Order,
    /// None for an order that never filled.
    pub fill: Option<Fill>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Order {
    pub id: i64,
    pub side: Option<String>,
    pub ticker: String,
    pub instrument: Option<Instrument>,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fill {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub price: Number,
    pub quantity: Number,
    pub filled_at: DateTime<Utc>,
    pub wallet_impact: FillImpact,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FillImpact {
    pub currency: String,
    pub net_value: Number,
    pub fx_rate: Option<Number>,
    #[serde(default)]
    pub taxes: Option<Value>,
}

/// One page of a history.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// As they came, for the caller to read one by one.
    pub items: Vec<Value>,
    /// The query of the next page, if there is one.
    pub next: Option<String>,
}
