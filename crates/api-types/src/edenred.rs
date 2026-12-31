//! Connecting an Edenred meal card ([spec 10](../../../docs/spec/10-edenred.md)):
//! the three steps of the setup and what they answer.
//!
//! The bodies that carry a password, a code or a PIN have a `Debug` written by
//! hand, so that no log ever shows one.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Body of `POST /api/edenred/setup`, step 1: the Edenred app's e-mail and
/// password. Edenred then e-mails a code.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct NewEdenredSetup {
    pub email: String,
    pub password: String,
    /// The connection that signs in again. Refused at the end when the login has
    /// none of its cards.
    #[serde(default)]
    #[ts(optional, type = "string | null")]
    pub connection_id: Option<Uuid>,
}

/// Answer to step 1, and to `POST /api/edenred/setup/{setup_id}/resend`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct EdenredSetupStarted {
    /// What steps 2 and 3 name. It works only for whoever started it.
    pub setup_id: Uuid,
    /// The e-mail the code went to, masked: `a•••@e•••.pt`.
    pub sent_to: String,
    /// When the setup ends if it isn't finished: 10 minutes after step 1.
    #[ts(type = "string")]
    pub expires_at: DateTime<Utc>,
}

/// Body of `POST /api/edenred/setup/{setup_id}/code`, step 2: the code Edenred
/// e-mailed.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct EdenredCode {
    pub code: String,
}

/// Body of `POST /api/edenred/setup/{setup_id}/pin`, step 3: the PIN the
/// Edenred app asks for when it opens.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct EdenredPin {
    pub pin: String,
}

/// A meal card that step 3 made an account of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct EdenredCardAccount {
    /// The account's id.
    pub id: Uuid,
    /// `Refeição •••• 4821`.
    pub name: String,
    /// The card was connected already: the account is the one it had, and
    /// its connection signed in again.
    pub existing: bool,
}

/// A card of the same Edenred login that Rahvo doesn't support yet: any but a
/// meal card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct EdenredOtherCard {
    /// Edenred's name of the product, such as `Edenred Educação`.
    pub product: String,
    /// The last four digits of the card number.
    pub number_end: String,
}

/// Answer to step 3: the connection, made or signed in again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct EdenredConnected {
    pub connection_id: Uuid,
    /// One per meal card.
    pub accounts: Vec<EdenredCardAccount>,
    /// The other cards, which got no account.
    pub unsupported: Vec<EdenredOtherCard>,
}

/// What `GET /api/connections` adds for an Edenred connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct EdenredDetails {
    /// The e-mail it signs in with, to fill in the form when it must sign in
    /// again. The password is never kept.
    pub email: String,
    /// When it syncs on its own next: never between 01:00 and 07:00 in Lisbon.
    /// Null when it must sign in again first.
    #[ts(type = "string | null")]
    pub next_sync_at: Option<DateTime<Utc>>,
    /// Since when Edenred is in maintenance, outside its nightly one.
    #[ts(type = "string | null")]
    pub maintenance_since: Option<DateTime<Utc>>,
    /// Since when every sync fails. After 24 hours the status is `error`.
    #[ts(type = "string | null")]
    pub failing_since: Option<DateTime<Utc>>,
}

// By hand, so that no log ever has a password, a code or a PIN.
impl std::fmt::Debug for NewEdenredSetup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NewEdenredSetup(…)")
    }
}

impl std::fmt::Debug for EdenredCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EdenredCode(…)")
    }
}

impl std::fmt::Debug for EdenredPin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EdenredPin(…)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_debug_shows_a_secret() {
        let setup = NewEdenredSetup {
            email: "alex@example.com".into(),
            password: "an invented password".into(),
            connection_id: None,
        };
        let code = EdenredCode {
            code: "123456".into(),
        };
        let pin = EdenredPin { pin: "1234".into() };
        let shown = format!("{setup:?} {code:?} {pin:?}");
        for secret in ["alex", "invented", "123456", "1234"] {
            assert!(!shown.contains(secret), "{shown}");
        }
    }
}
