//! A capacity-bounded, TTL'd key-value cache: `HashMap` for lookup, a queue with tombstones for
//! recency, and **time passed in as an argument**.
//!
//! * **The cache owns no clock.** Every method takes `now: Millis`. That is one parameter more than a
//!   `Clock` trait would need at each call site, and it buys the whole item's testability: no
//!   `Instant::now()` inside, no sleeping, no timer thread, no flaky test. `src/main.rs` is the only
//!   place that reads a real clock.
//! * **Expiry is lazy.** An entry becomes invisible the moment `now >= expires_at`, whether or not
//!   anything has swept it. Nothing walks the map on a timer, so a cache with 10k dead entries costs
//!   memory until the next `insert`/`sweep` touches them. That is the standard trade (Redis does the
//!   same) and it is why `occupied()` (slots held) and `live_len(now)` (slots usable) are two
//!   different numbers with two different names.
//! * **Recency is a queue with stale entries, not a linked list.** A `HashMap` cannot answer "which
//!   key is least recently used"; a `VecDeque<(K, epoch)>` can, provided each live slot remembers the
//!   epoch it was queued with. Re-touching a key pushes a new `(key, epoch)` pair and leaves the old
//!   pair behind as a tombstone to be skipped when it reaches the front. Real LRU caches
//!   (`lru`, `moka`, Redis) all do a variant of this, because the alternative — an intrusive doubly
//!   linked list — is `unsafe` in Rust.
//! * **`get` and `peek` are different operations.** `get(&mut self)` bumps recency; `peek(&self)` does
//!   not. A metrics scrape or a debug dump should not reorder eviction, and a `&self` reader cannot
//!   perturb state — so the API makes the choice explicit instead of hiding a mutation behind `&self`
//!   (which would need `Cell`/`Mutex` and would make the cache unusable from several threads for
//!   reads). The cost: `get` needs `&mut self`, so sharing a cache for reads *and* writes needs an
//!   outer lock.
//! * **`now + ttl` saturates.** `u64` milliseconds overflow after 584 million years, but a caller
//!   passing `now = u64::MAX` or a huge TTL must not get an entry that wraps to "already expired".
//!   `saturating_add` makes the worst case "expires at the end of time".
//! * **`capacity == 0` needs no special case.** `make_room` evicts while `slots > capacity`, so a
//!   zero-capacity cache inserts and immediately evicts its own entry: it retains nothing, which is
//!   the correct behaviour for "cache disabled by configuration", with no branch to forget.

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

/// Milliseconds, monotonic. The unit is in the name because a bare `u64` parameter is a bug factory.
pub type Millis = u64;

/// Cache counters, for the "is the cache working?" question.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub hits: u64,
    pub misses: u64,
    /// Removed because the cache was full.
    pub evictions: u64,
    /// Removed (or skipped) because the entry had expired.
    pub expirations: u64,
    /// Queue entries skipped because a newer `(key, epoch)` pair superseded them.
    pub stale_slots: u64,
    /// Times the queue was rebuilt from the map.
    pub compactions: u64,
}

struct Slot<V> {
    value: V,
    expires_at: Option<Millis>,
    /// The epoch this slot was queued with. A queue entry whose epoch does not match is a tombstone.
    epoch: u64,
}

impl<V> Slot<V> {
    /// Half-open interval: `now == expires_at` is already expired.
    fn is_live(&self, now: Millis) -> bool {
        self.expires_at.is_none_or(|expires_at| now < expires_at)
    }
}

pub struct Cache<K, V> {
    capacity: usize,
    default_ttl: Option<Millis>,
    slots: HashMap<K, Slot<V>>,
    /// Recency order, oldest first, with tombstones for every re-touched or removed key.
    order: VecDeque<(K, u64)>,
    epoch: u64,
    stats: Stats,
}

impl<K: Eq + Hash + Clone, V> Cache<K, V> {
    /// `default_ttl = None` means entries never expire; `Some(0)` means they expire immediately.
    pub fn new(capacity: usize, default_ttl: Option<Millis>) -> Self {
        Self {
            capacity,
            default_ttl,
            slots: HashMap::new(),
            order: VecDeque::new(),
            epoch: 0,
            stats: Stats::default(),
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Slots currently held, *including* entries that have expired but not been reclaimed.
    pub fn occupied(&self) -> usize {
        self.slots.len()
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    pub fn insert(&mut self, key: K, value: V, now: Millis) -> Option<V> {
        self.insert_with_ttl(key, value, self.default_ttl, now)
    }

    /// Insert with a per-entry TTL that overrides the default.
    pub fn insert_with_ttl(
        &mut self,
        key: K,
        value: V,
        ttl: Option<Millis>,
        now: Millis,
    ) -> Option<V> {
        let expires_at = ttl.map(|ms| now.saturating_add(ms));
        let replaced = self.slots.remove(&key).map(|slot| slot.value);

        self.epoch += 1;
        let epoch = self.epoch;
        self.slots.insert(
            key.clone(),
            Slot {
                value,
                expires_at,
                epoch,
            },
        );
        self.order.push_back((key, epoch));

        self.make_room(now);
        self.maybe_compact();
        replaced
    }

    /// Read *and* mark as most-recently-used. `None` if absent or expired.
    pub fn get(&mut self, key: &K, now: Millis) -> Option<&V> {
        match self.slots.get(key) {
            None => {
                self.stats.misses += 1;
                return None;
            }
            Some(slot) if !slot.is_live(now) => {
                // Reclaim eagerly: the caller just proved this key is dead, and a lookup is the
                // cheapest place to notice.
                self.slots.remove(key);
                self.stats.expirations += 1;
                self.stats.misses += 1;
                return None;
            }
            Some(_) => {}
        }

        self.touch(key);
        self.stats.hits += 1;
        self.slots.get(key).map(|slot| &slot.value)
    }

    /// Read *without* disturbing the eviction order. Takes `&self`, so it is the only reader that can
    /// run while the cache is otherwise borrowed immutably.
    pub fn peek(&self, key: &K, now: Millis) -> Option<&V> {
        self.slots
            .get(key)
            .filter(|slot| slot.is_live(now))
            .map(|slot| &slot.value)
    }

    pub fn contains(&self, key: &K, now: Millis) -> bool {
        self.peek(key, now).is_some()
    }

    /// Remove without bumping anything; returns the value if it was there (live or not).
    pub fn remove(&mut self, key: &K) -> Option<V> {
        self.slots.remove(key).map(|slot| slot.value)
    }

    /// Push a new `(key, epoch)` pair: the old pair for this key becomes a tombstone.
    fn touch(&mut self, key: &K) {
        self.epoch += 1;
        let epoch = self.epoch;
        if let Some(slot) = self.slots.get_mut(key) {
            slot.epoch = epoch;
            self.order.push_back((key.clone(), epoch));
        }
    }

    /// Evict until there is room: expired slots are reclaimed first (they are worthless), then the
    /// least-recently-used live slot.
    fn make_room(&mut self, now: Millis) {
        while self.slots.len() > self.capacity {
            let Some((key, epoch)) = self.order.pop_front() else {
                // Unreachable while the invariant "every live slot is queued once" holds; the
                // `break` keeps a broken invariant from becoming an infinite loop.
                break;
            };
            let matches_live_slot = self.slots.get(&key).is_some_and(|slot| slot.epoch == epoch);
            if !matches_live_slot {
                self.stats.stale_slots += 1;
                continue;
            }
            let expired = self.slots.get(&key).is_some_and(|slot| !slot.is_live(now));
            self.slots.remove(&key);
            if expired {
                self.stats.expirations += 1;
            } else {
                self.stats.evictions += 1;
            }
        }
    }

    /// Tombstones are what make the queue O(1) amortised, but an untouched cache would still grow it:
    /// rebuild from the map once the queue is far longer than the live set. Sorting by epoch restores
    /// the queue's "oldest first" meaning.
    fn maybe_compact(&mut self) {
        if self.order.len() <= 4 * self.capacity + 8 {
            return;
        }
        let mut keep: Vec<(K, u64)> = self
            .slots
            .iter()
            .map(|(key, slot)| (key.clone(), slot.epoch))
            .collect();
        keep.sort_by_key(|(_, epoch)| *epoch);
        self.order = keep.into();
        self.stats.compactions += 1;
    }

    /// Drop every expired slot and rebuild the queue (no tombstones left afterwards).
    /// Returns how many slots were reclaimed.
    pub fn sweep(&mut self, now: Millis) -> usize {
        let before = self.slots.len();
        self.slots.retain(|_, slot| slot.is_live(now));
        let reclaimed = before - self.slots.len();
        self.stats.expirations += reclaimed as u64;

        let mut keep: Vec<(K, u64)> = self
            .slots
            .iter()
            .map(|(key, slot)| (key.clone(), slot.epoch))
            .collect();
        keep.sort_by_key(|(_, epoch)| *epoch);
        self.order = keep.into();
        reclaimed
    }

    /// Live entries, in `HashMap` order — deliberately not LRU order, and the docs say so rather than
    /// implying an ordering the implementation does not have.
    pub fn iter_live(&self, now: Millis) -> impl Iterator<Item = (&K, &V)> + '_ {
        self.slots
            .iter()
            .filter(move |(_, slot)| slot.is_live(now))
            .map(|(key, slot)| (key, &slot.value))
    }

    /// Live entries in LRU order (least recent first), skipping tombstones. Linear in the queue
    /// length, so it exists for demos and tests rather than for hot paths.
    pub fn iter_lru(&self, now: Millis) -> Vec<(&K, &V)> {
        self.order
            .iter()
            .filter_map(|(key, epoch)| {
                let slot = self.slots.get(key)?;
                (slot.epoch == *epoch && slot.is_live(now)).then_some((key, &slot.value))
            })
            .collect()
    }

    /// Queue length, tombstones included. Exposed because the amortised bound ("the queue stays
    /// proportional to the live set") is a claim the tests measure rather than assert in prose.
    pub fn queued(&self) -> usize {
        self.order.len()
    }

    /// Live count. O(n) by design: I refuse to sweep inside a `&self` method.
    pub fn live_len(&self, now: Millis) -> usize {
        self.slots.values().filter(|slot| slot.is_live(now)).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tests are all `&'static str` keys: `Hash + Eq + Clone`, no allocation to reason about.
    fn new_cache(capacity: usize, ttl: Option<Millis>) -> Cache<&'static str, i32> {
        Cache::new(capacity, ttl)
    }

    #[test]
    fn insert_and_get_round_trip() {
        let mut cache = new_cache(4, Some(100));
        assert_eq!(cache.insert("a", 1, 0), None);
        assert_eq!(cache.get(&"a", 0), Some(&1));
        assert_eq!(cache.get(&"missing", 0), None);
        assert_eq!(cache.stats().hits, 1);
        assert_eq!(cache.stats().misses, 1);
    }

    #[test]
    fn expiry_boundary_is_half_open() {
        let mut cache = new_cache(4, Some(10));
        cache.insert("a", 1, 0);
        assert_eq!(cache.peek(&"a", 9), Some(&1), "9 ms into a 10 ms ttl");
        assert_eq!(cache.peek(&"a", 10), None, "now == expires_at is expired");
    }

    #[test]
    fn expired_entries_are_invisible_to_readers() {
        let mut cache = new_cache(4, Some(10));
        cache.insert("a", 1, 0);
        assert_eq!(cache.get(&"a", 11), None);
        assert_eq!(cache.live_len(11), 0);
        // `get` reclaimed it eagerly, so the slot is gone rather than merely hidden.
        assert_eq!(cache.occupied(), 0);
        assert_eq!(cache.stats().expirations, 1);
    }

    #[test]
    fn per_entry_ttl_overrides_the_default() {
        let mut cache = new_cache(4, Some(10));
        cache.insert("short", 1, 0);
        cache.insert_with_ttl("long", 2, Some(1_000), 0);
        assert_eq!(cache.peek(&"short", 50), None);
        assert_eq!(cache.peek(&"long", 50), Some(&2));
    }

    #[test]
    fn lru_evicts_the_least_recently_used() {
        let mut cache = new_cache(2, None);
        cache.insert("a", 1, 0);
        cache.insert("b", 2, 0);
        assert_eq!(cache.get(&"a", 1), Some(&1), "a is now the most recent");
        cache.insert("c", 3, 2);
        assert_eq!(cache.peek(&"a", 2), Some(&1), "a survived");
        assert_eq!(cache.peek(&"b", 2), None, "b was the LRU victim");
        assert_eq!(cache.stats().evictions, 1);
    }

    #[test]
    fn peek_does_not_change_the_eviction_order() {
        let mut cache = new_cache(2, None);
        cache.insert("a", 1, 0);
        cache.insert("b", 2, 0);
        assert_eq!(cache.peek(&"a", 1), Some(&1));
        cache.insert("c", 3, 2);
        assert_eq!(cache.peek(&"a", 2), None, "peeking did not save a");
        assert_eq!(cache.peek(&"b", 2), Some(&2));
    }

    #[test]
    fn occupied_counts_slots_and_live_len_counts_usable_entries() {
        let mut cache = new_cache(8, Some(10));
        cache.insert("a", 1, 0);
        cache.insert("b", 2, 0);
        assert_eq!(cache.occupied(), 2);
        assert_eq!(cache.live_len(20), 0, "both expired, neither reclaimed");
        assert_eq!(cache.occupied(), 2);
        assert_eq!(cache.sweep(20), 2);
        assert_eq!(cache.occupied(), 0);
        assert_eq!(cache.queued(), 0, "a sweep leaves no tombstones behind");
    }

    #[test]
    fn replacing_a_key_returns_the_old_value_and_does_not_grow_the_cache() {
        let mut cache = new_cache(4, None);
        assert_eq!(cache.insert("a", 1, 0), None);
        assert_eq!(cache.insert("a", 2, 1), Some(1));
        assert_eq!(cache.occupied(), 1);
        assert_eq!(cache.peek(&"a", 1), Some(&2));
    }

    #[test]
    fn zero_capacity_retains_nothing() {
        let mut cache = new_cache(0, None);
        assert_eq!(cache.insert("a", 1, 0), None);
        assert_eq!(cache.occupied(), 0, "the only slot was evicted immediately");
        assert_eq!(cache.peek(&"a", 0), None);
        assert_eq!(cache.stats().evictions, 1);
    }

    #[test]
    fn no_ttl_never_expires_and_overflow_saturates() {
        let mut cache = new_cache(4, None);
        cache.insert("forever", 1, 0);
        assert_eq!(cache.peek(&"forever", u64::MAX), Some(&1));

        // `now + ttl` near the end of the range must saturate, not wrap into "already expired".
        let mut cache = new_cache(4, Some(1_000));
        let late = u64::MAX - 5;
        cache.insert("late", 2, late);
        assert_eq!(
            cache.peek(&"late", late),
            Some(&2),
            "wrapping would make this None"
        );
        assert_eq!(cache.peek(&"late", u64::MAX), None);
    }

    #[test]
    fn evicting_pops_one_entry_per_insert_so_the_queue_stays_steady() {
        let capacity = 4;
        let mut cache = new_cache(capacity, None);
        for i in 0..500u64 {
            // Six keys against four slots: every insert past the fourth both evicts and pushes, so
            // the queue is self-limiting -- the steady-state case, where tombstones cannot pile up.
            let key = ["a", "b", "c", "d", "e", "f"][(i % 6) as usize];
            cache.insert(key, i as i32, i);
            assert!(
                cache.queued() <= capacity + 2,
                "queue grew to {} at insert {i}",
                cache.queued()
            );
            assert!(cache.occupied() <= capacity);
        }
        assert!(cache.stats().evictions > 0);
        assert_eq!(cache.occupied(), capacity);
    }

    #[test]
    fn repeated_replacement_compacts_the_queue() {
        // The opposite case: one key, replaced 500 times. Nothing is ever evicted, so every insert
        // leaves a tombstone and the queue grows -- which is exactly what `maybe_compact` bounds.
        let capacity = 4;
        let bound = 4 * capacity + 8;
        let mut cache = new_cache(capacity, None);
        for i in 0..500u64 {
            cache.insert("a", i as i32, i);
            assert!(
                cache.queued() <= bound,
                "queue grew to {} at insert {i}, bound is {bound}",
                cache.queued()
            );
        }
        assert!(cache.stats().compactions > 0, "the queue was never rebuilt");
        assert_eq!(cache.occupied(), 1);
        assert_eq!(cache.stats().stale_slots, 0, "nothing ever needed evicting");
    }

    #[test]
    fn a_stale_queue_entry_is_skipped_not_evicted() {
        let mut cache = new_cache(2, None);
        cache.insert("a", 1, 0);
        cache.insert("b", 2, 0);
        cache.get(&"a", 1); // queues a second `(a, epoch)` pair; the first becomes a tombstone
        cache.insert("c", 3, 2);
        assert_eq!(
            cache.stats().stale_slots,
            1,
            "the superseded `(a, epoch)` pair was skipped"
        );
        assert_eq!(cache.stats().evictions, 1);
        assert_eq!(
            cache.peek(&"a", 2),
            Some(&1),
            "a is still here, twice-queued"
        );
        assert_eq!(cache.peek(&"b", 2), None, "b was the genuine LRU victim");
    }

    #[test]
    fn iter_lru_reports_least_recent_first() {
        let mut cache = new_cache(8, None);
        cache.insert("a", 1, 0);
        cache.insert("b", 2, 0);
        cache.insert("c", 3, 0);
        cache.get(&"a", 1);

        let order: Vec<&str> = cache.iter_lru(1).into_iter().map(|(key, _)| *key).collect();
        assert_eq!(order, ["b", "c", "a"]);
    }
}
