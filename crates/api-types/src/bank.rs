//! Connecting a bank (spec 02).

use chrono::{DateTime, NaiveDate, Utc};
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

/// Answer to `POST /api/connections` and `POST /api/connections/{id}/renew`:
/// where the user signs in at the bank. Valid for 15 minutes, once.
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
    /// When the last sync of every account ended well. Null before the first.
    #[ts(type = "string | null")]
    pub synced_at: Option<DateTime<Utc>>,
    /// Why the last syncs failed, while they do: `network`, `bank_unavailable`,
    /// `rate_limited`, `session_ended` or `bank_refused`.
    pub last_error: Option<String>,
    /// When "Sync now" works again (at most every 15 minutes). Null: now.
    #[ts(type = "string | null")]
    pub sync_again_at: Option<DateTime<Utc>>,
    /// Ask for a renewal now: the access ends within 14 days or ended, and the
    /// user did not put it off (`POST /api/connections/{id}/snooze`).
    pub warning: bool,
    /// Since when nothing syncs, once the access is over. Null while it lasts.
    #[ts(type = "string | null")]
    pub stopped_at: Option<DateTime<Utc>>,
    /// The user removed it: only its accounts and their data are left.
    pub removed: bool,
}

/// Why days are missing from an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum GapReason {
    /// The access had ended, and at the renewal the bank no longer gave them.
    ConsentLapsed,
    /// The access was there, but nothing was read for longer than the bank
    /// goes back.
    NotSynced,
}

/// Days the bank never gave, both included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct AccountGap {
    #[ts(type = "string")]
    pub from: NaiveDate,
    #[ts(type = "string")]
    pub to: NaiveDate,
    pub reason: GapReason,
}

/// What started a sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum SyncTrigger {
    /// One of the four a day.
    Scheduled,
    /// "Sync now".
    OnDemand,
    /// Right after the account was connected.
    First,
    /// Right after its connection was made again.
    Renewal,
}

/// An item of `GET /api/connections/{id}/runs` and of the answer to
/// `POST /api/connections/{id}/sync`: one sync of one account, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct SyncRun {
    pub id: Uuid,
    pub account_id: Option<Uuid>,
    pub trigger: SyncTrigger,
    /// The days asked for.
    #[ts(type = "string | null")]
    pub date_from: Option<NaiveDate>,
    #[ts(type = "string | null")]
    pub date_to: Option<NaiveDate>,
    #[ts(type = "string")]
    pub started_at: DateTime<Utc>,
    #[ts(type = "string")]
    pub finished_at: DateTime<Utc>,
    /// Booked and pending transactions the bank sent in the account's currency.
    pub received: u32,
    /// Booked ones new to Rahvo.
    pub inserted: u32,
    /// Booked ones Rahvo had already.
    pub known: u32,
    /// Not booked yet: shown, not part of the record.
    pub pending: u32,
    /// Transactions that could not be read: kept as they came.
    pub unread: u32,
    /// What the bank reported minus what Rahvo derived, on the reported day.
    /// Not zero: a transaction is missing or doubled.
    #[ts(type = "number | null")]
    pub balance_off_minor: Option<i64>,
    /// Why it failed, as in [`Connection::last_error`], or `paused`.
    pub error: Option<String>,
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
