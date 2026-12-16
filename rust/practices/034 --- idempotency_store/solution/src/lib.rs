//! In-memory idempotency store with deterministic timestamps.

use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdempotencyOutcome<V> {
    Fresh(V),
    Replayed(V),
}

impl<V> IdempotencyOutcome<V> {
    pub fn is_replayed(&self) -> bool {
        matches!(self, IdempotencyOutcome::Replayed(_))
    }

    pub fn into_response(self) -> V {
        match self {
            IdempotencyOutcome::Fresh(value) | IdempotencyOutcome::Replayed(value) => value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdempotencyError {
    EmptyKey,
    FingerprintMismatch(String),
}

impl fmt::Display for IdempotencyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IdempotencyError::EmptyKey => write!(f, "idempotency key must not be empty"),
            IdempotencyError::FingerprintMismatch(key) => {
                write!(f, "request fingerprint does not match stored response for key '{key}'")
            }
        }
    }
}

impl std::error::Error for IdempotencyError {}

struct Entry<V> {
    fingerprint: String,
    response: V,
    expires_at_ms: u64,
}

pub struct IdempotencyStore<V> {
    ttl_ms: u64,
    entries: HashMap<String, Entry<V>>,
}

impl<V> IdempotencyStore<V> {
    pub fn new(ttl_ms: u64) -> Self {
        Self {
            ttl_ms,
            entries: HashMap::new(),
        }
    }

    pub fn sweep(&mut self, now_ms: u64) -> usize {
        let before = self.entries.len();
        self.entries.retain(|_, entry| now_ms < entry.expires_at_ms);
        before - self.entries.len()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl<V: Clone> IdempotencyStore<V> {
    pub fn execute<F>(
        &mut self,
        key: &str,
        fingerprint: &str,
        now_ms: u64,
        handler: F,
    ) -> Result<IdempotencyOutcome<V>, IdempotencyError>
    where
        F: FnOnce() -> V,
    {
        if key.trim().is_empty() {
            return Err(IdempotencyError::EmptyKey);
        }
        let expired = self
            .entries
            .get(key)
            .map(|entry| now_ms >= entry.expires_at_ms)
            .unwrap_or(false);
        if expired {
            self.entries.remove(key);
        }
        if let Some(entry) = self.entries.get(key) {
            if entry.fingerprint != fingerprint {
                return Err(IdempotencyError::FingerprintMismatch(key.to_string()));
            }
            return Ok(IdempotencyOutcome::Replayed(entry.response.clone()));
        }
        let response = handler();
        self.entries.insert(
            key.to_string(),
            Entry {
                fingerprint: fingerprint.to_string(),
                response: response.clone(),
                expires_at_ms: now_ms.saturating_add(self.ttl_ms),
            },
        );
        Ok(IdempotencyOutcome::Fresh(response))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn first_request_is_fresh_and_replays_without_handler() {
        let mut store = IdempotencyStore::<String>::new(1_000);
        let calls = Cell::new(0);
        let first = store
            .execute("key-1", "fp-a", 100, || {
                calls.set(calls.get() + 1);
                "response".to_string()
            })
            .unwrap();
        assert_eq!(first, IdempotencyOutcome::Fresh("response".to_string()));
        assert!(!first.is_replayed());
        assert_eq!(first.into_response(), "response");

        let replay = store
            .execute("key-1", "fp-a", 200, || {
                calls.set(calls.get() + 1);
                "different".to_string()
            })
            .unwrap();
        assert_eq!(replay, IdempotencyOutcome::Replayed("response".to_string()));
        assert!(replay.is_replayed());
        assert_eq!(replay.into_response(), "response");
        assert_eq!(calls.get(), 1);
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn mismatched_fingerprint_conflicts_and_keeps_original() {
        let mut store = IdempotencyStore::<String>::new(1_000);
        let calls = Cell::new(0);
        store
            .execute("key-1", "fp-a", 100, || {
                calls.set(calls.get() + 1);
                "original".to_string()
            })
            .unwrap();
        let err = store
            .execute("key-1", "fp-b", 200, || {
                calls.set(calls.get() + 1);
                "overwrite".to_string()
            })
            .unwrap_err();
        assert_eq!(err, IdempotencyError::FingerprintMismatch("key-1".into()));
        assert_eq!(calls.get(), 1);
        let replay = store
            .execute("key-1", "fp-a", 300, || unreachable!())
            .unwrap();
        assert_eq!(replay, IdempotencyOutcome::Replayed("original".to_string()));
    }

    #[test]
    fn entries_expire_at_exact_boundary() {
        let mut store = IdempotencyStore::<i32>::new(100);
        let calls = Cell::new(0);
        let first = store
            .execute("key", "fp", 1_000, || {
                calls.set(calls.get() + 1);
                1
            })
            .unwrap();
        assert_eq!(first, IdempotencyOutcome::Fresh(1));
        let replay = store
            .execute("key", "fp", 1_099, || {
                calls.set(calls.get() + 1);
                2
            })
            .unwrap();
        assert_eq!(replay, IdempotencyOutcome::Replayed(1));
        assert_eq!(calls.get(), 1);
        let fresh = store
            .execute("key", "fp", 1_100, || {
                calls.set(calls.get() + 1);
                2
            })
            .unwrap();
        assert_eq!(fresh, IdempotencyOutcome::Fresh(2));
        assert_eq!(calls.get(), 2);
        let replay = store
            .execute("key", "fp", 1_199, || unreachable!())
            .unwrap();
        assert_eq!(replay, IdempotencyOutcome::Replayed(2));
    }

    #[test]
    fn keys_are_independent() {
        let mut store = IdempotencyStore::<&'static str>::new(1_000);
        let a = store.execute("a", "fp", 0, || "A").unwrap();
        let b = store.execute("b", "fp", 0, || "B").unwrap();
        assert_eq!(a, IdempotencyOutcome::Fresh("A"));
        assert_eq!(b, IdempotencyOutcome::Fresh("B"));
        assert_eq!(store.len(), 2);
        assert!(!store.is_empty());
    }

    #[test]
    fn sweep_removes_only_expired_entries() {
        let mut store = IdempotencyStore::<i32>::new(100);
        store.execute("a", "fp", 0, || 1).unwrap();
        store.execute("b", "fp", 50, || 2).unwrap();
        assert_eq!(store.sweep(100), 1);
        assert_eq!(store.len(), 1);
        assert_eq!(store.sweep(149), 0);
        assert_eq!(store.sweep(150), 1);
        assert!(store.is_empty());
    }

    #[test]
    fn blank_keys_are_rejected_without_running_handler() {
        let mut store = IdempotencyStore::<i32>::new(100);
        let calls = Cell::new(0);
        let err = store
            .execute("   ", "fp", 0, || {
                calls.set(calls.get() + 1);
                1
            })
            .unwrap_err();
        assert_eq!(err, IdempotencyError::EmptyKey);
        assert_eq!(calls.get(), 0);
        assert!(store.is_empty());
    }
}

