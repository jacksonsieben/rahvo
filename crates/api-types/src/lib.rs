//! Types of the JSON API, the single source for the app's TypeScript types.
//!
//! Each type derives [`ts_rs::TS`] and is written to
//! `app/src/lib/api/generated/` by `cargo test -p api-types` (the `export`
//! tests ts-rs adds). CI fails if the committed files differ from that output.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Body of `GET /health`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Health {
    pub status: HealthStatus,
}

/// Whether the API is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum HealthStatus {
    Ok,
}

impl Health {
    pub const OK: Self = Self {
        status: HealthStatus::Ok,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_serializes_as_the_app_expects() {
        let json = serde_json::to_value(Health::OK).unwrap();
        assert_eq!(json, serde_json::json!({ "status": "ok" }));
    }
}
