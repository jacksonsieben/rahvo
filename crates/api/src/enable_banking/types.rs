//! What the Enable Banking API sends and takes, as far as Rahvo uses it. Fields
//! it doesn't name are ignored; a [`FetchedTransaction`] keeps them all.
//!
//! Types with somebody's accounts or transactions have no `Debug`, so they can't
//! end up in the log.

use std::fmt;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// An id that gives access together with the application's key. Encrypt it
/// ([`crate::vault`]) before it goes to the database; it never goes to the app.
macro_rules! secret_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, PartialEq, Eq, Deserialize)]
        pub struct $name(String);

        impl $name {
            pub fn new(id: impl Into<String>) -> Self {
                Self(id.into())
            }

            pub fn secret(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(concat!(stringify!($name), "(…)"))
            }
        }
    };
}

secret_id!(
    /// One consent of one user at one bank.
    SessionId
);
secret_id!(
    /// An account within one session. A new session gives it a new one; what
    /// stays is [`Account::identification_hash`].
    AccountUid
);

/// `GET /application`.
#[derive(Debug, Clone, Deserialize)]
pub struct ApplicationInfo {
    pub name: String,
    pub environment: Environment,
    /// Whether Enable Banking has activated it.
    pub active: bool,
    pub redirect_urls: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Environment {
    Production,
    /// Pretend banks only.
    Sandbox,
}

/// A bank the user can connect.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Bank {
    pub name: String,
    pub country: String,
    pub logo: String,
    /// The longest a consent may last there, in seconds.
    pub maximum_consent_validity: i64,
    /// Supported, but not well tested yet.
    #[serde(default)]
    pub beta: bool,
}

/// A bank by name and country, which together identify it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankRef {
    pub name: String,
    pub country: String,
}

/// `POST /auth`, for a personal account.
#[derive(Debug, Clone, Serialize)]
pub struct AuthorizationRequest {
    pub access: Access,
    #[serde(rename = "aspsp")]
    pub bank: BankRef,
    /// Comes back with the user, to tell that the consent is theirs.
    pub state: String,
    /// One of the addresses registered at Enable Banking.
    pub redirect_url: String,
    pub psu_type: PsuType,
    /// The language of Enable Banking's own pages (`pt`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PsuType {
    Personal,
    Business,
}

/// How long a consent lasts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Access {
    pub valid_until: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthorizationStarted {
    /// Where the user gives the consent.
    pub url: String,
}

/// `POST /sessions`.
#[derive(Deserialize)]
pub struct NewSession {
    pub session_id: SessionId,
    pub accounts: Vec<Account>,
    #[serde(rename = "aspsp")]
    pub bank: BankRef,
    pub access: Access,
}

/// `GET /sessions/{id}`.
#[derive(Debug, Clone, Deserialize)]
pub struct Session {
    pub status: SessionStatus,
    pub access: Access,
    #[serde(rename = "aspsp")]
    pub bank: BankRef,
    /// The accounts the user allowed.
    pub accounts: Vec<AccountUid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SessionStatus {
    Authorized,
    Cancelled,
    Closed,
    Expired,
    Invalid,
    PendingAuthorization,
    ReturnedFromBank,
    Revoked,
    #[serde(other)]
    Unknown,
}

/// An account at a bank.
#[derive(Clone, Deserialize)]
pub struct Account {
    /// Missing when the bank lists the account but doesn't let it be read.
    pub uid: Option<AccountUid>,
    /// The same in every session: finds the account again after a renewal.
    pub identification_hash: String,
    #[serde(default)]
    pub identification_hashes: Vec<String>,
    pub account_id: Option<AccountId>,
    /// Usually the holder's name.
    pub name: Option<String>,
    /// What the bank or the user calls the account.
    pub details: Option<String>,
    pub product: Option<String>,
    pub currency: String,
    #[serde(rename = "cash_account_type")]
    pub kind: AccountKind,
    /// The most that may be owed on it.
    #[serde(default, deserialize_with = "if_readable")]
    pub credit_limit: Option<Amount>,
}

/// Something only shown never costs the account it comes with.
fn if_readable<'de, D: Deserializer<'de>>(input: D) -> Result<Option<Amount>, D::Error> {
    let value = Value::deserialize(input)?;
    Ok(Amount::deserialize(&value).ok())
}

#[derive(Clone, PartialEq, Eq, Deserialize)]
pub struct AccountId {
    pub iban: Option<String>,
    /// For an account without an IBAN.
    pub other: Option<OtherId>,
}

#[derive(Clone, PartialEq, Eq, Deserialize)]
pub struct OtherId {
    pub identification: String,
    pub scheme_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum AccountKind {
    #[serde(rename = "CACC")]
    Current,
    #[serde(rename = "CARD")]
    Card,
    #[serde(rename = "CASH")]
    Cash,
    #[serde(rename = "LOAN")]
    Loan,
    #[serde(rename = "SVGS")]
    Savings,
    /// `OTHR`, or one added since.
    #[serde(other)]
    Other,
}

/// Money as the API writes it: `{"amount": "1.23", "currency": "EUR"}`.
#[derive(Clone, PartialEq, Eq, Deserialize)]
pub struct Amount {
    pub currency: String,
    /// A decimal number, in major units.
    pub amount: String,
}

#[derive(Clone, Deserialize)]
pub struct Balance {
    #[serde(rename = "balance_amount")]
    pub amount: Amount,
    /// ISO 20022: `CLBD` is the booked balance at the end of the day, `ITAV` what
    /// is available now, …
    #[serde(rename = "balance_type")]
    pub kind: String,
    pub reference_date: Option<NaiveDate>,
    pub last_change_date_time: Option<DateTime<Utc>>,
}

/// Which transactions to ask for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TransactionQuery {
    pub date_from: Option<NaiveDate>,
    pub date_to: Option<NaiveDate>,
    /// As far back as the bank goes (`strategy=longest`), for the first sync:
    /// `date_from` is then only the earliest day wanted, `date_to` is ignored,
    /// and the bank's own limit is no error.
    pub longest: bool,
}

/// One page of `GET /accounts/{uid}/transactions`.
#[derive(Deserialize)]
pub struct TransactionPage {
    pub transactions: Vec<FetchedTransaction>,
    #[serde(default, deserialize_with = "not_empty")]
    pub continuation_key: Option<String>,
}

fn not_empty<'de, D: Deserializer<'de>>(input: D) -> Result<Option<String>, D::Error> {
    Ok(Option::<String>::deserialize(input)?.filter(|key| !key.is_empty()))
}

/// A transaction as it came, and what Rahvo reads from it. One that can't be
/// read doesn't cost the others (spec 02, "Errors").
#[derive(Clone)]
pub struct FetchedTransaction {
    /// Everything the bank sent, for the record's `raw`.
    pub raw: Value,
    /// `None` when it lacks something required, or has it in another form.
    pub read: Option<Transaction>,
}

impl<'de> Deserialize<'de> for FetchedTransaction {
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        let raw = Value::deserialize(input)?;
        let read = Transaction::deserialize(&raw).ok();
        Ok(Self { raw, read })
    }
}

#[derive(Clone, Deserialize)]
pub struct Transaction {
    /// The bank's own id, when it gives one that stays the same.
    pub entry_reference: Option<String>,
    /// Only good to ask for the transaction's details: may change between calls.
    pub transaction_id: Option<String>,
    /// Without a sign: `direction` has it.
    #[serde(rename = "transaction_amount")]
    pub amount: Amount,
    #[serde(rename = "credit_debit_indicator")]
    pub direction: Direction,
    pub status: TransactionStatus,
    pub booking_date: Option<NaiveDate>,
    pub value_date: Option<NaiveDate>,
    pub transaction_date: Option<NaiveDate>,
    pub creditor: Option<Party>,
    pub creditor_account: Option<AccountId>,
    pub debtor: Option<Party>,
    pub debtor_account: Option<AccountId>,
    /// What the payer wrote, or the bank.
    pub remittance_information: Option<Vec<String>>,
    pub reference_number: Option<String>,
    pub merchant_category_code: Option<String>,
    pub bank_transaction_code: Option<BankTransactionCode>,
    pub balance_after_transaction: Option<Amount>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Direction {
    #[serde(rename = "CRDT")]
    In,
    #[serde(rename = "DBIT")]
    Out,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum TransactionStatus {
    #[serde(rename = "BOOK")]
    Booked,
    #[serde(rename = "PDNG")]
    Pending,
    #[serde(rename = "HOLD")]
    Hold,
    #[serde(rename = "SCHD")]
    Scheduled,
    #[serde(rename = "CNCL")]
    Cancelled,
    #[serde(rename = "RJCT")]
    Rejected,
    /// `OTHR`, or one added since.
    #[serde(other)]
    Other,
}

/// Who paid, or was paid.
#[derive(Clone, PartialEq, Eq, Deserialize)]
pub struct Party {
    pub name: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Deserialize)]
pub struct BankTransactionCode {
    pub description: Option<String>,
    pub code: Option<String>,
    pub sub_code: Option<String>,
}
