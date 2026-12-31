//! Connecting a bank (spec 02) or a Trading 212 account (spec 08).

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
    /// Edenred asks for the code it e-mails again: nothing syncs until the
    /// person signs in again.
    ReauthRequired,
}

/// What a connection reads from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum ConnectionProvider {
    /// A bank, through Enable Banking.
    Bank,
    /// A Trading 212 account, with a key its owner made.
    Trading212,
    /// An Edenred meal card, through the Edenred app's API (spec 10).
    Edenred,
}

/// An item of `GET /api/connections`: one access to one bank, or one Trading 212
/// account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Connection {
    pub id: Uuid,
    pub provider: ConnectionProvider,
    /// The bank's name, `Trading 212` or `Edenred`.
    pub institution: String,
    /// The bank's; null for Trading 212 and Edenred.
    pub country: Option<String>,
    pub status: ConnectionStatus,
    /// When the access ends, in RFC 3339. Null for a Trading 212 key without an
    /// end date.
    #[ts(type = "string | null")]
    pub consent_expires_at: Option<DateTime<Utc>>,
    #[ts(type = "string")]
    pub created_at: DateTime<Utc>,
    /// When the last sync of every account ended well. Null before the first.
    #[ts(type = "string | null")]
    pub synced_at: Option<DateTime<Utc>>,
    /// Why the last syncs failed, while they do: `network`, `bank_unavailable`,
    /// `rate_limited`, `session_ended`, `wrong_period` (the bank doesn't give
    /// the days Rahvo asked for) or `bank_refused`. For Trading 212 also
    /// `key_refused`, `key_lost`, `unexpected_answer`, and `scope_…` for a
    /// permission the key lacks. For Edenred `network`, `rate_limited`,
    /// `maintenance`, `edenred_changed` (an answer Rahvo doesn't understand),
    /// `reauth_required` or `key_lost`.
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
    /// Only for Trading 212.
    pub trading212: Option<Trading212Details>,
    /// Only for Edenred.
    pub edenred: Option<crate::edenred::EdenredDetails>,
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
    /// The balances of a meal card's movements don't follow one another: at
    /// least one in those days didn't come.
    MissingMovement,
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
    /// What moved in those days that no transaction explains, with its sign.
    /// Only a meal card's balances say it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub unexplained_minor: Option<i64>,
}

/// Which Trading 212: the two have separate accounts and keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum Trading212Environment {
    /// Real money.
    Live,
    /// The practice account.
    Demo,
}

/// What a Trading 212 connection says besides what a bank's does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Trading212Details {
    pub environment: Trading212Environment,
    /// The last four characters of the key; empty when it is too short to tell.
    pub key_end: String,
    #[ts(type = "string")]
    pub key_added_at: DateTime<Utc>,
    /// How far its first sync has got, while it runs.
    pub first_sync: Option<FirstSync>,
}

/// The first sync of a Trading 212 account, which may take minutes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct FirstSync {
    /// In the order they run.
    pub steps: Vec<FirstSyncStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct FirstSyncStep {
    pub part: FirstSyncPart,
    pub state: FirstSyncState,
    /// How many pages were read.
    pub pages: u32,
    /// The day the oldest item read is from.
    #[ts(type = "string | null")]
    pub back_to: Option<NaiveDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum FirstSyncPart {
    /// What the account and its holdings are worth.
    Value,
    /// Deposits, withdrawals, interest and fees.
    Transactions,
    Dividends,
    Orders,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum FirstSyncState {
    Waiting,
    Running,
    Done,
    Failed,
}

/// Body of `POST /api/trading212/connections`: a key made in Trading 212, which
/// is checked before anything is stored.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct NewTrading212Connection {
    pub key: String,
    pub secret: String,
    pub environment: Trading212Environment,
    /// What the account is called in Rahvo.
    pub name: String,
    /// The last day the key works, if it was given one: Rahvo warns before.
    #[serde(default)]
    #[ts(optional, type = "string | null")]
    pub expires_on: Option<NaiveDate>,
}

/// Body of `PUT /api/trading212/connections/{id}/key`: another key of the same
/// account.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Trading212Key {
    pub key: String,
    pub secret: String,
    #[serde(default)]
    #[ts(optional, type = "string | null")]
    pub expires_on: Option<NaiveDate>,
}

// By hand, so that no log ever has a key.
impl std::fmt::Debug for NewTrading212Connection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NewTrading212Connection(…)")
    }
}

impl std::fmt::Debug for Trading212Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Trading212Key(…)")
    }
}

/// Answer to `POST /api/trading212/values`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ValuesRefreshed {
    /// How many accounts were read just now: none within a minute of the last
    /// time.
    pub refreshed: u32,
}

/// What a sync read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum SyncJob {
    /// The transactions.
    History,
    /// What an investment account is worth.
    Value,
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
    /// Right after its connection was made again, or its key replaced.
    Renewal,
    /// The app was opened.
    Opened,
}

/// An item of `GET /api/connections/{id}/runs` and of the answer to
/// `POST /api/connections/{id}/sync`: one sync of one account, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct SyncRun {
    pub id: Uuid,
    pub account_id: Option<Uuid>,
    pub job: SyncJob,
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
