//! Repeated failures make the wait grow (`rahvo_domain::auth::wait_after_failures`).
//!
//! Counted per email in memory, the same for an email that has an account and
//! one that has not, so the wait says nothing about who has an account. A
//! restart forgets the counts; that is fine for one server.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use rahvo_domain::auth::wait_after_failures;

/// After an hour without a failure the count starts again.
const FORGET_AFTER: Duration = Duration::from_secs(60 * 60);
/// Past this many emails, the forgotten ones are dropped.
const PRUNE_ABOVE: usize = 10_000;

#[derive(Clone, Default)]
pub struct Throttle(Arc<Mutex<HashMap<String, Failures>>>);

#[derive(Clone, Copy)]
struct Failures {
    count: u32,
    last: Instant,
}

impl Throttle {
    /// How long `key` must still wait before its next try, if at all.
    pub fn wait(&self, key: &str) -> Option<Duration> {
        let map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let failures = map.get(key)?;
        let elapsed = failures.last.elapsed();
        if elapsed >= FORGET_AFTER {
            return None;
        }
        Duration::from_secs(wait_after_failures(failures.count))
            .checked_sub(elapsed)
            .filter(|left| !left.is_zero())
    }

    pub fn failed(&self, key: &str) {
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if map.len() > PRUNE_ABOVE {
            map.retain(|_, failures| failures.last.elapsed() < FORGET_AFTER);
        }
        let now = Instant::now();
        let failures = map.entry(key.to_owned()).or_insert(Failures {
            count: 0,
            last: now,
        });
        if failures.last.elapsed() >= FORGET_AFTER {
            failures.count = 0;
        }
        failures.count = failures.count.saturating_add(1);
        failures.last = now;
    }

    pub fn succeeded(&self, key: &str) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_failures_are_free_and_the_sixth_try_waits() {
        let throttle = Throttle::default();
        for _ in 0..4 {
            throttle.failed("ana@example.com");
            assert_eq!(throttle.wait("ana@example.com"), None);
        }
        throttle.failed("ana@example.com");
        assert!(throttle.wait("ana@example.com").is_some());
        assert_eq!(throttle.wait("rui@example.com"), None);
    }

    #[test]
    fn a_success_clears_the_count() {
        let throttle = Throttle::default();
        for _ in 0..5 {
            throttle.failed("ana@example.com");
        }
        throttle.succeeded("ana@example.com");
        assert_eq!(throttle.wait("ana@example.com"), None);
    }
}
