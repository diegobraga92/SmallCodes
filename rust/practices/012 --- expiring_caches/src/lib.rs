//! A keyed cache where entries can expire. The clock is passed in as an integer
//! tick rather than read from the system, so expiry is perfectly deterministic
//! and testable. It is generic over any hashable key and any value.

use std::collections::HashMap;
use std::hash::Hash;

struct Entry<V> {
    value: V,
    /// `None` never expires; `Some(t)` expires at tick `t`.
    expires_at: Option<u64>,
}

/// A generic cache with optional per-entry time-to-live.
pub struct TtlCache<K, V> {
    entries: HashMap<K, Entry<V>>,
}

impl<K: Eq + Hash, V> Default for TtlCache<K, V> {
    fn default() -> Self {
        TtlCache {
            entries: HashMap::new(),
        }
    }
}

impl<K: Eq + Hash, V> TtlCache<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert `value` under `key`. `ttl` is a number of ticks from `now`; `None`
    /// means the entry never expires.
    pub fn insert(&mut self, key: K, value: V, ttl: Option<u64>, now: u64) {
        let expires_at = ttl.map(|t| now + t);
        self.entries.insert(key, Entry { value, expires_at });
    }

    /// Borrow the live value for `key` at tick `now`, or `None` if absent or
    /// already expired.
    pub fn get(&self, key: &K, now: u64) -> Option<&V> {
        let entry = self.entries.get(key)?;
        match entry.expires_at {
            Some(t) if now >= t => None,
            _ => Some(&entry.value),
        }
    }

    /// Remove every expired entry at `now`; returns how many were dropped.
    pub fn purge(&mut self, now: u64) -> usize {
        let before = self.entries.len();
        self.entries
            .retain(|_, e| e.expires_at.is_none_or(|t| now < t));
        before - self.entries.len()
    }

    /// Number of stored entries, including any that are logically expired but
    /// not yet purged.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
