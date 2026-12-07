//! A keyed cache where entries can expire. The clock is passed in as an integer
//! tick rather than read from the system, so expiry is deterministic and
//! testable. Generic over any hashable key and any value.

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
        self.entries.retain(|_, e| e.expires_at.is_none_or(|t| now < t));
        before - self.entries.len()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_expire_on_schedule() {
        let mut cache = TtlCache::new();
        cache.insert("session", 42, Some(10), 100);
        assert_eq!(cache.get(&"session", 100), Some(&42));
        assert_eq!(cache.get(&"session", 109), Some(&42));
        assert_eq!(cache.get(&"session", 110), None); // at expiry tick it is gone
    }

    #[test]
    fn none_ttl_never_expires() {
        let mut cache = TtlCache::new();
        cache.insert("perm", "v", None, 0);
        assert_eq!(cache.get(&"perm", u64::MAX), Some(&"v"));
    }

    #[test]
    fn purge_removes_only_expired() {
        let mut cache = TtlCache::new();
        cache.insert(1, "a", Some(5), 0);
        cache.insert(2, "b", None, 0);
        cache.insert(3, "c", Some(100), 0);
        assert_eq!(cache.len(), 3);
        assert_eq!(cache.purge(6), 1);
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(&1, 6), None);
        assert_eq!(cache.get(&2, 6), Some(&"b"));
        assert_eq!(cache.get(&3, 6), Some(&"c"));
        assert!(!cache.is_empty());
    }
}
