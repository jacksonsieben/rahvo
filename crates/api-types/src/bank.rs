//! Connecting a bank (spec 02).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::month::AccountKind;

/// An item of `GET /api/banks?country=PT`: a bank whose personal accounts can
/// be connected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Bank {
    pub name: String,
    /// Two letters (`PT`).
    pub country: String,
    /// How many days the access lasts before it has to be renewed: the most the
    /// bank allows, up to 180.
    pub consent_days: u32,
    /// Enable Banking still tests it: it may fail.
    pub beta: bool,
}

/// Body of `POST /api/connections`: the bank to sign in at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct NewConnection {
    /// Its name, as `GET /api/banks` gives it.
    pub bank: String,
    pub country: String,
}

/// Answer to `POST /api/connections`: where the user signs in at the bank.
/// Valid for 15 minutes, once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ConnectionStarted {
    pub url: String,
}

/// The state of a bank connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum ConnectionStatus {
    Active,
    /// The access ends within 14 days.
    Expiring,
    Expired,
    /// The bank ended it before its time.
    Revoked,
    /// Syncs keep failing.
    Error,
}

/// An item of `GET /api/connections`: one access to one bank.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Connection {
    pub id: Uuid,
    /// The bank's name.
    pub institution: String,
    pub country: String,
    pub status: ConnectionStatus,
    /// When the access ends, in RFC 3339.
    #[ts(type = "string")]
    pub consent_expires_at: DateTime<Utc>,
    #[ts(type = "string")]
    pub created_at: DateTime<Utc>,
}

/// Body of `PATCH /api/accounts/{id}`: what to change; what is left out stays.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct AccountUpdate {
    #[serde(default)]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub kind: Option<AccountKind>,
    #[serde(default)]
    #[ts(optional)]
    pub tracked: Option<bool>,
}

/// Body of `POST /api/accounts/{id}/merge`: the account kept by hand that the
/// connected account `{id}` takes the place of. The account kept by hand
/// stays, with its transactions, and is synced from then on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct AccountMerge {
    pub manual_account_id: Uuid,
}
