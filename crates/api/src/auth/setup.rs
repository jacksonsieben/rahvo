//! The first account. While the server has no user it prints a one-time setup
//! code in its log when it starts; whoever creates the first account must type
//! it, which proves they run the server. That account is the admin. Once a user
//! exists the code is gone and `POST /api/setup` is refused: there is no other
//! way to create an account from outside (the admin adds people).

use std::sync::{Arc, Mutex, PoisonError};

use rahvo_domain::auth::{canonical_setup_code, setup_code};
use rand_core::{OsRng, RngCore};
use sqlx::PgPool;

/// The code of this run, kept in memory only and in canonical form (capitals,
/// no dash). None once the first account exists, or if there were users when
/// the server started.
#[derive(Clone, Default)]
pub struct SetupCode(Arc<Mutex<Option<String>>>);

impl SetupCode {
    /// Sets the code (as printed, `K7QM-4TPA`).
    pub fn set(&self, code: &str) {
        *self.lock() = Some(canonical_setup_code(code));
    }

    pub(crate) fn clear(&self) {
        *self.lock() = None;
    }

    /// Whether `typed` is the code. Compares every character whatever the
    /// first difference, so the time taken does not tell how much was right.
    pub(crate) fn matches(&self, typed: &str) -> bool {
        let typed = canonical_setup_code(typed);
        let guard = self.lock();
        let Some(code) = guard.as_deref() else {
            return false;
        };
        code.len() == typed.len()
            && code
                .bytes()
                .zip(typed.bytes())
                .fold(0u8, |diff, (a, b)| diff | (a ^ b))
                == 0
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Whether the server still has no user.
pub(crate) async fn needed(pool: &PgPool) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT NOT EXISTS (SELECT 1 FROM users)")
        .fetch_one(pool)
        .await
}

/// At startup: if there is no user yet, makes a new code, keeps it and returns
/// it to be printed.
pub async fn prepare(pool: &PgPool, setup: &SetupCode) -> Result<Option<String>, sqlx::Error> {
    if !needed(pool).await? {
        setup.clear();
        return Ok(None);
    }
    let mut bytes = [0u8; 8];
    OsRng.fill_bytes(&mut bytes);
    let code = setup_code(&bytes);
    setup.set(&code);
    Ok(Some(code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_matches_however_it_is_typed() {
        let setup = SetupCode::default();
        setup.set("K7QM-4TPA");
        assert!(setup.matches("K7QM-4TPA"));
        assert!(setup.matches("k7qm 4tpa"));
        assert!(!setup.matches("K7QM-4TPB"));
        assert!(!setup.matches("K7QM-4TP"));
        assert!(!setup.matches(""));
    }

    #[test]
    fn no_code_matches_nothing() {
        let setup = SetupCode::default();
        assert!(!setup.matches(""));
        setup.set("K7QM-4TPA");
        setup.clear();
        assert!(!setup.matches("K7QM-4TPA"));
    }
}
