//! Personal access tokens, which only read (issue #124).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Body of `POST /api/me/tokens`: a new token that only reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct NewAccessToken {
    /// What it is for (`Support, December`): at most 60 characters.
    pub name: String,
    /// How many days it lasts, from 1 to 90; 30 when null or left out.
    #[serde(default)]
    pub days: Option<u32>,
}

/// Whether a token still opens the API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum AccessTokenStatus {
    Active,
    Expired,
    Revoked,
}

/// One request made with a token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct AccessTokenUse {
    #[ts(type = "string")]
    pub used_at: DateTime<Utc>,
    /// `GET`, or the write that was refused.
    pub method: String,
    /// The route, without its query string (`/api/month`).
    pub path: String,
    /// A write the token may not make: answered 403 `read_only_token`.
    pub refused: bool,
}

/// A token as its owner sees it in Settings: never the token itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct AccessToken {
    pub id: Uuid,
    pub name: String,
    pub status: AccessTokenStatus,
    #[ts(type = "string")]
    pub created_at: DateTime<Utc>,
    #[ts(type = "string")]
    pub expires_at: DateTime<Utc>,
    #[ts(type = "string | null")]
    pub revoked_at: Option<DateTime<Utc>>,
    /// The latest request made with it; null before the first.
    pub last_use: Option<AccessTokenUse>,
    /// How many requests were made with it.
    pub uses: u32,
}

/// Body of a successful `POST /api/me/tokens`: the token, shown this once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct AccessTokenCreated {
    pub token: AccessToken,
    /// What to send as `Authorization: Bearer`. Only its hash is kept: lost, it
    /// can't be shown again.
    pub secret: String,
}
