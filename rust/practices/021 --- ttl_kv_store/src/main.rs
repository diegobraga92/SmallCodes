//! An in-memory key-value store with per-key TTL.
//!
//! Two decisions carry the item:
//!
//! * **Expiry is lazy.** Nothing runs in the background: a read checks the
//!   deadline and removes the entry on its way out. That keeps the type
//!   single-threaded and simple to reason about, at the cost that a key nobody
//!   reads again still occupies memory -- which is what `prune_expired` is for.
//! * **Time is an argument where it matters.** `get_at` / `set_with_ttl_at` take
//!   an `Instant`; the convenience methods pass `Instant::now()`. Tests therefore
//!   need no `sleep`, and a 100 ms TTL is checked instantly and deterministically.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// A stored value and, optionally, the first instant at which it is invalid.
#[derive(Debug)]
struct Entry {
    value: String,
    expires_at: Option<Instant>,
}

/// A key-value store where a value can carry a deadline.
///
/// Reads take `&mut self` because expiry is lazy: `get` can remove the entry it is
/// about to return, so it needs exclusive access. An *active* design (a reaper
/// thread, or `Rc<RefCell<_>>`) would let reads take `&self` at the cost of a
/// background task or a lock -- see the README for that trade.
#[derive(Debug, Default)]
pub struct KvStore {
    map: HashMap<String, Entry>,
}

impl KvStore {
    /// An empty store. `Default` is implemented too, so `KvStore::default()`
    /// works inside derived impls.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts `key` with no deadline, replacing any previous value *and*
    /// deadline.
    ///
    /// Takes `impl Into<String>`: a caller holding a `String` moves it in with no
    /// copy, and a caller with a literal does not have to write `.to_string()` at
    /// every call. Rust has no overloading, and taking `&str` would force a copy
    /// for owned input.
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.set_with_ttl_at(Instant::now(), key, value, None);
    }

    /// Inserts `key` with a deadline measured from now.
    pub fn set_with_ttl(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
        ttl: Option<Duration>,
    ) {
        self.set_with_ttl_at(Instant::now(), key, value, ttl);
    }

    /// Inserts `key` with a deadline measured from `now` -- the testable form.
    pub fn set_with_ttl_at(
        &mut self,
        now: Instant,
        key: impl Into<String>,
        value: impl Into<String>,
        ttl: Option<Duration>,
    ) {
        // why: the deadline is computed once, at write time. Storing the duration
        // and re-adding it on every read would push the deadline forward on each
        // access -- a *sliding* TTL, which is a different feature (and a cache
        // that never expires under load).
        let expires_at = ttl.map(|duration| now + duration);
        self.map.insert(
            key.into(),
            Entry {
                value: value.into(),
                expires_at,
            },
        );
    }

    /// Returns the live value for `key`, or `None` if it is missing or expired.
    ///
    /// `&str`, not `&String`: the caller gets what it needs and cannot accidentally
    /// depend on the storage type.
    pub fn get(&mut self, key: &str) -> Option<&str> {
        self.get_at(Instant::now(), key)
    }

    /// Returns the live value for `key` as of `now`.
    pub fn get_at(&mut self, now: Instant, key: &str) -> Option<&str> {
        if self.is_expired_at(now, key) {
            self.map.remove(key);
            return None;
        }
        self.map.get(key).map(|entry| entry.value.as_str())
    }

    /// Removes `key`; true when a live value was deleted.
    pub fn delete(&mut self, key: &str) -> bool {
        self.delete_at(Instant::now(), key)
    }

    /// Removes `key` as of `now`; false when it was missing or already expired.
    pub fn delete_at(&mut self, now: Instant, key: &str) -> bool {
        if self.is_expired_at(now, key) {
            // why: deleting an expired key reports `false` -- the caller asked
            // whether a *live* value disappeared, and none did. The entry is still
            // reclaimed, so calling `delete` twice does not leak.
            self.map.remove(key);
            return false;
        }
        self.map.remove(key).is_some()
    }

    /// Entries currently held, **including** expired ones nobody has read yet.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// True when no entry is held; expired-but-unread entries still count.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Removes every expired entry and returns how many were dropped.
    ///
    /// why: lazy expiry cannot reclaim keys that are never read again, so a store
    /// that mostly writes needs this called periodically. Returning the count --
    /// rather than `()` -- is the only observable evidence that the sweep did
    /// anything, in a test and in a metric.
    pub fn prune_expired(&mut self, now: Instant) -> usize {
        let before = self.map.len();
        self.map.retain(|_, entry| match entry.expires_at {
            Some(deadline) => now < deadline,
            None => true,
        });
        before - self.map.len()
    }

    /// Whether `key` holds a deadline that has already arrived.
    fn is_expired_at(&self, now: Instant, key: &str) -> bool {
        match self.map.get(key).and_then(|entry| entry.expires_at) {
            // why: `>=`, not `>`: a deadline is the *first* invalid instant, so
            // `now == deadline` is expired. With `>`, a zero-length TTL would last
            // one tick, and the boundary test would pass for the wrong reason.
            Some(deadline) => now >= deadline,
            None => false,
        }
    }
}

fn main() {
    let mut store = KvStore::new();
    let now = Instant::now();

    store.set("name", "Diego");
    println!("name        -> {:?}", store.get("name"));

    store.set_with_ttl_at(now, "session", "abc123", Some(Duration::from_secs(60)));
    println!(
        "session+59s -> {:?}",
        store.get_at(now + Duration::from_secs(59), "session")
    );
    println!(
        "session+60s -> {:?}",
        store.get_at(now + Duration::from_secs(60), "session")
    );
    println!("len         -> {}", store.len());
}

#[cfg(test)]
mod tests {
    use super::KvStore;
    use std::time::{Duration, Instant};

    #[test]
    fn set_and_get_round_trip() {
        let mut store = KvStore::new();
        store.set("name", "Diego");
        assert_eq!(store.get("name"), Some("Diego"));
        assert_eq!(store.get("missing"), None);
    }

    #[test]
    fn overwrite_replaces_the_value() {
        let mut store = KvStore::new();
        store.set("key", "v1");
        store.set("key", "v2");
        assert_eq!(store.get("key"), Some("v2"));
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn a_plain_set_clears_an_existing_deadline() {
        let t0 = Instant::now();
        let mut store = KvStore::new();
        store.set_with_ttl_at(t0, "k", "short", Some(Duration::from_millis(10)));
        store.set("k", "forever");

        // Ten seconds later the value is still there: the second write carried no
        // deadline, and a deadline must not survive an overwrite.
        assert_eq!(store.get_at(t0 + Duration::from_secs(10), "k"), Some("forever"));
    }

    #[test]
    fn the_deadline_is_the_first_expired_instant() {
        let t0 = Instant::now();
        let mut store = KvStore::new();
        store.set_with_ttl_at(t0, "k", "v", Some(Duration::from_millis(100)));

        assert_eq!(store.get_at(t0 + Duration::from_millis(99), "k"), Some("v"));
        assert_eq!(store.get_at(t0 + Duration::from_millis(100), "k"), None);
        // The read itself reclaimed the entry -- lazy expiry has to clean up on
        // access, or the map would only ever grow.
        assert!(store.is_empty());
    }

    #[test]
    fn a_zero_length_ttl_is_expired_immediately() {
        let t0 = Instant::now();
        let mut store = KvStore::new();
        store.set_with_ttl_at(t0, "k", "v", Some(Duration::ZERO));
        assert_eq!(store.get_at(t0, "k"), None);
    }

    #[test]
    fn without_a_deadline_the_value_never_expires() {
        let t0 = Instant::now();
        let mut store = KvStore::new();
        store.set_with_ttl_at(t0, "k", "v", None);
        assert_eq!(store.get_at(t0 + Duration::from_secs(86_400), "k"), Some("v"));
    }

    #[test]
    fn delete_reports_whether_a_live_value_existed() {
        let t0 = Instant::now();
        let mut store = KvStore::new();

        assert!(!store.delete_at(t0, "missing"));

        store.set("live", "v");
        assert!(store.delete_at(t0, "live"));
        assert!(!store.delete_at(t0, "live"));

        store.set_with_ttl_at(t0, "stale", "v", Some(Duration::from_millis(5)));
        assert!(!store.delete_at(t0 + Duration::from_millis(5), "stale"));
        // ... but the entry is gone either way.
        assert!(store.is_empty());
    }

    #[test]
    fn prune_removes_only_expired_entries_and_counts_them() {
        let t0 = Instant::now();
        let mut store = KvStore::new();
        store.set_with_ttl_at(t0, "a", "1", Some(Duration::from_millis(10)));
        store.set_with_ttl_at(t0, "b", "2", Some(Duration::from_millis(20)));
        store.set("c", "3");

        let later = t0 + Duration::from_millis(15);
        assert_eq!(store.prune_expired(later), 1, "only `a` has expired");
        assert_eq!(store.len(), 2);
        assert_eq!(store.prune_expired(later), 0, "nothing left to prune");
    }

    #[test]
    fn accepts_both_str_and_owned_string() {
        let mut store = KvStore::new();
        store.set("literal", "value");
        store.set(String::from("owned"), String::from("value"));
        assert_eq!(store.get("literal"), Some("value"));
        assert_eq!(store.get("owned"), Some("value"));
    }
}

