//! Types of the JSON API, the single source for the app's TypeScript types.
//!
//! Each type derives [`ts_rs::TS`] and is written to
//! `app/src/lib/api/generated/` by `cargo test -p api-types` (the `export`
//! tests ts-rs adds). CI fails if the committed files differ from that output.

pub mod analytics;
pub mod bank;
pub mod card;
pub mod category;
pub mod instalment;
pub mod investment;
pub mod month;
pub mod review;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Body of `GET /health`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Health {
    pub status: HealthStatus,
    /// The server's version (`0.1.0`), so an app can say which Rahvo it found
    /// and refuse one too old for it.
    pub version: String,
}

/// Whether the API is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum HealthStatus {
    Ok,
}

impl Health {
    /// Up, at `version`.
    pub fn ok(version: impl Into<String>) -> Self {
        Self {
            status: HealthStatus::Ok,
            version: version.into(),
        }
    }
}

/// Body of `GET /api/open-banking`: whether banks can be connected on this
/// server. Without credentials the app says why not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct OpenBankingStatus {
    /// The server has its Enable Banking credentials.
    pub configured: bool,
    /// The country whose banks the app lists first (`PT`).
    pub country: String,
    /// The server has a master key, which is all a Trading 212 account needs.
    pub trading212: bool,
}

/// Body of `GET /api/setup`: whether this server still needs its first account,
/// and whether people may create their own. Public, so the app knows which of
/// "Create the first account", "Sign in" and "Create an account" to offer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct SetupStatus {
    pub needed: bool,
    /// `RAHVO_SIGN_UP=open`, and the server sends email to confirm theirs:
    /// `POST /api/sign-up` takes new accounts.
    pub sign_up_open: bool,
    /// The providers to offer on the sign-in screen, in this order.
    pub providers: Vec<SignInProvider>,
}

/// A provider people may sign in with, besides their password: the app opens
/// `GET /api/oauth/{id}/start` in the browser. It only opens accounts that
/// exist, also when sign-up is open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct SignInProvider {
    /// `google`, `github` or `oidc`.
    pub id: String,
    /// What people call it (`Google`).
    pub name: String,
}

/// Body of `POST /api/setup`: the first account, which becomes the admin. Only
/// while the server has no user, and only with the code the server printed in
/// its log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct SetupRequest {
    /// The setup code (`K7QM-4TPA`); case, spaces and dashes are ignored.
    pub code: String,
    pub name: String,
    pub email: String,
    pub password: String,
}

/// Body of `POST /api/session`: signing in with an email and a password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct SignInRequest {
    pub email: String,
    pub password: String,
}

/// Body of `POST /api/sign-up`: someone creates their own account, when the
/// server allows it (`SetupStatus::sign_up_open`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct SignUpRequest {
    pub name: String,
    pub email: String,
    pub password: String,
}

/// Body of `POST /api/users`: the admin adds a person to this server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct NewUser {
    pub name: String,
    pub email: String,
    pub password: String,
}

/// The signed-in user: the body of `GET /api/me`, and of a successful
/// `POST /api/session`, `POST /api/setup` or `POST /api/sign-up`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Me {
    pub id: Uuid,
    pub name: String,
    pub email: Option<String>,
    /// One or two letters for the avatar, from the name.
    pub initials: String,
    pub is_admin: bool,
    /// The provider this session was opened with (`Google`); null for a
    /// password.
    pub signed_in_with: Option<String>,
    /// Set while the account must confirm its email: until then the rest of the
    /// API answers 403 `email_unconfirmed`. Null once it needs nothing.
    pub email_confirmation: Option<EmailConfirmation>,
}

/// Where confirming an account's email stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct EmailConfirmation {
    /// The server sends email. When it doesn't, the account waits for whoever
    /// runs it.
    pub can_send: bool,
    /// A code was sent and still works.
    pub code_sent: bool,
    /// Seconds before another code may be sent; 0 now.
    pub resend_in_seconds: u32,
    /// Where to write for help (the email's Reply-To), if the server has one.
    pub contact: Option<String>,
}

/// Body of `POST /api/me/email/confirm`: the code the email brought. The
/// answer is the new [`Me`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct EmailCode {
    pub code: String,
}

/// Body of `PUT /api/me/email`: the right email, for an account that typed a
/// wrong one and hasn't confirmed it. A code goes to it; the answer is the new
/// [`Me`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct EmailChange {
    pub email: String,
}

/// Body of `PATCH /api/me`: what a person changes of their own profile. The
/// answer is the new [`Me`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ProfileUpdate {
    pub name: String,
}

/// Body of `PUT /api/me/password`: a person changes their own password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct PasswordChange {
    /// The password they sign in with now.
    pub current: String,
    pub new: String,
}

/// Another user, as the admin sees it: the body of a successful
/// `POST /api/users`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct User {
    pub id: Uuid,
    pub name: String,
    pub email: Option<String>,
    pub is_admin: bool,
}

/// The body of every error: `{"error": {"code", "message"}}`. `code` is stable
/// snake_case for programs; `message` is English for people.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ErrorDetail {
    pub code: String,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_serializes_as_the_app_expects() {
        let json = serde_json::to_value(Health::ok("0.1.0")).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "status": "ok", "version": "0.1.0" })
        );
    }

    #[test]
    fn me_serializes_with_snake_case_fields() {
        let me = Me {
            id: Uuid::nil(),
            name: "Alex".to_owned(),
            email: Some("alex@example.com".to_owned()),
            initials: "A".to_owned(),
            is_admin: true,
            signed_in_with: None,
            email_confirmation: Some(EmailConfirmation {
                can_send: true,
                code_sent: true,
                resend_in_seconds: 42,
                contact: Some("support@rahvo.app".to_owned()),
            }),
        };
        let json = serde_json::to_value(me).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "id": "00000000-0000-0000-0000-000000000000",
                "name": "Alex",
                "email": "alex@example.com",
                "initials": "A",
                "is_admin": true,
                "signed_in_with": null,
                "email_confirmation": {
                    "can_send": true,
                    "code_sent": true,
                    "resend_in_seconds": 42,
                    "contact": "support@rahvo.app",
                },
            })
        );
    }
}
