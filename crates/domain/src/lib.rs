//! Rahvo's domain rules ([spec 01](../../../docs/spec/01-domain.md)).
//!
//! Pure functions and types only: no database, network, file or clock access and
//! no async runtime, so the same rules run in the API and inside the Tauri app
//! ([ADR 0001](../../../docs/adr/0001-stack.md)). Anything that needs I/O lives in
//! the crate that calls these.

pub mod access_token;
pub mod annotation;
pub mod auth;
pub mod bank;
pub mod card;
pub mod categorise;
pub mod category;
pub mod edenred;
pub mod email;
pub mod flow;
pub mod history;
pub mod instalment;
pub mod investment;
pub mod month;
pub mod oauth;
pub mod record;
pub mod sync;
pub mod transfer;
