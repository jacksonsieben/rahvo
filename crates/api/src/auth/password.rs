//! Password hashes: argon2id with its default cost (19 MiB, 2 passes), stored as
//! a PHC string so the cost can rise later without breaking old hashes.

use std::sync::LazyLock;

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use rand_core::OsRng;

use crate::ApiError;

/// A hash to check against when the email has no password, so a wrong email
/// takes as long as a wrong password and the timing tells nothing.
static NOBODY: LazyLock<String> =
    LazyLock::new(|| hash_now("no one has this password").expect("hashing a fixed password works"));

fn hash_now(password: &str) -> Result<String, argon2::password_hash::Error> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
}

fn verify_now(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|hash| {
        Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok()
    })
}

/// Hashes a new password, off the async threads: it takes tens of milliseconds.
pub(crate) async fn hash(password: String) -> Result<String, ApiError> {
    tokio::task::spawn_blocking(move || hash_now(&password))
        .await
        .map_err(|error| {
            tracing::error!(%error, "password hashing stopped");
            ApiError::internal()
        })?
        .map_err(|error| {
            tracing::error!(%error, "password hashing failed");
            ApiError::internal()
        })
}

/// Whether `password` matches `hash`. With no hash (no such user) it still
/// does the work, and answers no.
pub(crate) async fn verify(password: String, hash: Option<String>) -> bool {
    tokio::task::spawn_blocking(move || match hash {
        Some(hash) => verify_now(&password, &hash),
        None => {
            verify_now(&password, &NOBODY);
            false
        }
    })
    .await
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The preview's fake user (deploy/preview/seed.sql) signs in with a
    /// password written next to its hash; this keeps the two together.
    #[test]
    fn the_preview_password_matches_its_hash() {
        let seed = include_str!("../../../../deploy/preview/seed.sql");
        let hash = seed
            .split('\'')
            .find(|part| part.starts_with("$argon2id$"))
            .expect("the seed has a password hash");
        assert!(verify_now("rahvo preview only", hash));
    }

    #[tokio::test]
    async fn a_hash_verifies_its_password_only() {
        let hash = hash("correct horse battery".to_owned()).await.unwrap();
        assert!(hash.starts_with("$argon2id$"), "{hash}");
        assert!(verify("correct horse battery".to_owned(), Some(hash.clone())).await);
        assert!(!verify("correct horse battery!".to_owned(), Some(hash)).await);
    }

    #[tokio::test]
    async fn the_same_password_hashes_differently() {
        let first = hash("correct horse battery".to_owned()).await.unwrap();
        let second = hash("correct horse battery".to_owned()).await.unwrap();
        assert_ne!(first, second);
    }

    #[tokio::test]
    async fn no_hash_or_a_broken_one_never_verifies() {
        assert!(!verify("no one has this password".to_owned(), None).await);
        assert!(!verify("anything at all".to_owned(), Some("not a hash".to_owned())).await);
    }
}
