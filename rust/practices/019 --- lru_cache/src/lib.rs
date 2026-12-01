//! A capacity-bounded LRU cache with O(1) `get`, `put` and `peek`.
//!
//! The cache is hand-rolled on purpose: `lru`/`linked-hash-map` give you the
//! answer, but the interview question is the invariant underneath it -- *every
//! key in the map is in the list exactly once, and the list order is recency
//! order* -- and that invariant is what gets tested here.
//!
//! # Design
//!
//! Three pieces cooperate:
//!
//! * a [`HashMap`] from key to **slot index** -- this is what makes lookup O(1);
//! * a slab, `Vec<Option<Node<K, V>>>`, that stores the entries and can hand a
//!   freed slot to the next insertion (a `Vec` index is a stable handle, which
//!   is why the list can be intrusive without `Rc<RefCell<_>>` or raw pointers);
//! * `head`/`tail` indices with `prev`/`next` links inside each node, ordered
//!   most-recently-used first.
//!
//! `get` unlinks the node and pushes it to the front. `put` either updates in
//! place (and refreshes) or, when full, unlinks the tail -- the least recently
//! used entry -- and recycles its slot.
//!
//! # Complexity
//!
//! `get`, `peek` and `put` are O(1) expected and O(1) space; the whole cache is
//! O(capacity). Hashing is the only non-constant part: O(1) *expected*, O(n)
//! worst case if an attacker controls the keys and can force collisions.
//!
//! # Example
//!
//! ```
//! use lru_cache::LruCache;
//!
//! let mut cache = LruCache::new(2);
//! cache.put(1, "a");
//! cache.put(2, "b");
//! cache.get(&1);                                  // 1 is now the MRU entry
//! assert_eq!(cache.put(3, "c"), Some((2, "b")));  // so 2 is evicted
//! assert_eq!(cache.peek(&1), Some(&"a"));
//! ```

use std::collections::HashMap;
use std::hash::Hash;

/// One entry in the recency list.
///
/// The node owns its key so eviction can report *which* key left the cache
/// without a second hash lookup; the map owns a copy for the same reason
/// lookups are O(1). That duplication is why `K: Clone` is required -- see the
/// README for the alternatives and what they cost instead.
struct Node<K, V> {
    key: K,
    value: V,
    prev: Option<usize>,
    next: Option<usize>,
}

/// A bounded cache that evicts the least recently used entry when full.
///
/// Recency is defined by *use*: [`put`](LruCache::put) and [`get`](LruCache::get)
/// both mark an entry as most recently used, while [`peek`](LruCache::peek)
/// deliberately does not.
pub struct LruCache<K, V> {
    capacity: usize,
    /// key -> slab slot. `index.len()` is the number of live entries.
    index: HashMap<K, usize>,
    /// Slot storage. `None` marks a freed slot; indices are stable handles.
    slots: Vec<Option<Node<K, V>>>,
    /// Freed slots, reused before growing the slab.
    free: Vec<usize>,
    /// Most recently used, then ..., then `tail` = least recently used.
    head: Option<usize>,
    tail: Option<usize>,
}

impl<K: Eq + Hash + Clone, V> LruCache<K, V> {
    /// Creates a cache that holds at most `capacity` entries.
    ///
    /// A capacity of zero is legal and means "cache disabled": nothing is ever
    /// stored and every `put` hands the value straight back.
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            index: HashMap::new(),
            slots: Vec::new(),
            free: Vec::new(),
            head: None,
            tail: None,
        }
    }

    /// The configured bound.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Number of live entries. Never exceeds [`capacity`](Self::capacity).
    pub fn len(&self) -> usize {
        self.index.len()
    }

    /// True when no entry is stored.
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// Returns the value for `key` and marks it most recently used.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        // why: `get` takes `&mut self` because it mutates recency. A cache that
        // let `&self` lookups reorder the list would need interior mutability,
        // and then it could not hand out a `&V` tied to the receiver borrow.
        let slot = *self.index.get(key)?;
        self.unlink(slot);
        self.push_front(slot);
        Some(&self.slot(slot).value)
    }

    /// Returns the value for `key` **without** changing recency.
    pub fn peek(&self, key: &K) -> Option<&V> {
        // why: `peek` exists for introspection (tests, metrics, "what would be
        // evicted next?"). Using `get` for that would rewrite the eviction order.
        let slot = *self.index.get(key)?;
        Some(&self.slot(slot).value)
    }

    /// Inserts `key`, returning the entry evicted to make room, if any.
    ///
    /// Overwriting an existing key refreshes its recency and returns `None`:
    /// replacing a value is not an eviction, so a caller that needs to clean up
    /// the old value must do it before the call.
    pub fn put(&mut self, key: K, value: V) -> Option<(K, V)> {
        if self.capacity == 0 {
            // why: returning the value instead of panicking keeps a configured
            // size of zero meaningful -- it is how a cache gets switched off.
            return Some((key, value));
        }

        if let Some(&slot) = self.index.get(&key) {
            // why: the node keeps its slot and its key; only the value and the
            // recency change, so nothing has to be cloned or rehashed.
            self.slot_mut(slot).value = value;
            self.unlink(slot);
            self.push_front(slot);
            return None;
        }

        let evicted = if self.index.len() == self.capacity {
            let tail = self.tail.expect("a full cache has a tail");
            // why: unlink *before* taking the node out of the slab -- the slot
            // is about to be recycled, and `unlink` is what repairs `head`,
            // `tail` and the neighbouring links. Skipping it leaves `tail`
            // pointing at a dead slot, which is how the oracle test caught this.
            self.unlink(tail);
            let node = self.take_slot(tail);
            self.index.remove(&node.key);
            Some((node.key, node.value))
        } else {
            None
        };

        let slot = self.alloc(Node {
            key: key.clone(),
            value,
            prev: None,
            next: None,
        });
        self.index.insert(key, slot);
        self.push_front(slot);
        evicted
    }

    /// Clears every entry, keeping the capacity and the allocated slab.
    pub fn clear(&mut self) {
        self.index.clear();
        self.slots.clear();
        self.free.clear();
        self.head = None;
        self.tail = None;
    }

    // ---- internals -------------------------------------------------------

    fn slot(&self, i: usize) -> &Node<K, V> {
        self.slots[i].as_ref().expect("live slot")
    }

    fn slot_mut(&mut self, i: usize) -> &mut Node<K, V> {
        self.slots[i].as_mut().expect("live slot")
    }

    /// Detaches a node from the list without freeing it.
    fn unlink(&mut self, i: usize) {
        let (prev, next) = {
            let node = self.slot(i);
            (node.prev, node.next)
        };
        match prev {
            Some(p) => self.slot_mut(p).next = next,
            None => self.head = next,
        }
        match next {
            Some(n) => self.slot_mut(n).prev = prev,
            None => self.tail = prev,
        }
        let node = self.slot_mut(i);
        node.prev = None;
        node.next = None;
    }

    /// Makes `i` the most recently used node. The node must be unlinked first.
    fn push_front(&mut self, i: usize) {
        let old_head = self.head;
        {
            let node = self.slot_mut(i);
            node.prev = None;
            node.next = old_head;
        }
        if let Some(h) = old_head {
            self.slot_mut(h).prev = Some(i);
        }
        self.head = Some(i);
        if self.tail.is_none() {
            self.tail = Some(i);
        }
    }

    /// Takes a node out of its slot and returns the slot to the free list.
    fn take_slot(&mut self, i: usize) -> Node<K, V> {
        let node = self.slots[i].take().expect("live slot");
        self.free.push(i);
        node
    }

    /// Puts a node into a recycled slot, or appends a new one.
    fn alloc(&mut self, node: Node<K, V>) -> usize {
        match self.free.pop() {
            Some(i) => {
                self.slots[i] = Some(node);
                i
            }
            None => {
                self.slots.push(Some(node));
                self.slots.len() - 1
            }
        }
    }

}

#[cfg(test)]
mod tests {
    use super::LruCache;

    /// A deliberately naive reference implementation: a `Vec` ordered
    /// most-recently-used first. O(n) per operation and obviously correct, so it
    /// can adjudicate the fast one.
    struct Naive {
        capacity: usize,
        entries: Vec<(u32, u32)>,
    }

    impl Naive {
        fn new(capacity: usize) -> Self {
            Self {
                capacity,
                entries: Vec::new(),
            }
        }

        fn get(&mut self, key: u32) -> Option<u32> {
            let pos = self.entries.iter().position(|(k, _)| *k == key)?;
            let entry = self.entries.remove(pos);
            self.entries.insert(0, entry);
            Some(entry.1)
        }

        fn put(&mut self, key: u32, value: u32) -> Option<(u32, u32)> {
            if self.capacity == 0 {
                return Some((key, value));
            }
            if let Some(pos) = self.entries.iter().position(|(k, _)| *k == key) {
                self.entries.remove(pos);
                self.entries.insert(0, (key, value));
                return None;
            }
            let evicted = if self.entries.len() == self.capacity {
                self.entries.pop()
            } else {
                None
            };
            self.entries.insert(0, (key, value));
            evicted
        }
    }

    #[test]
    fn evicts_least_recently_used() {
        let mut cache = LruCache::new(2);
        cache.put(1, "a");
        cache.put(2, "b");
        assert_eq!(cache.put(3, "c"), Some((1, "a")));
        assert_eq!(cache.peek(&2), Some(&"b"));
        assert_eq!(cache.peek(&3), Some(&"c"));
    }

    #[test]
    fn get_refreshes_recency() {
        let mut cache = LruCache::new(2);
        cache.put(1, "a");
        cache.put(2, "b");
        assert_eq!(cache.get(&1), Some(&"a"));
        // 1 was just used, so 2 is now the eviction candidate.
        assert_eq!(cache.put(3, "c"), Some((2, "b")));
        assert_eq!(cache.peek(&1), Some(&"a"));
    }

    #[test]
    fn peek_does_not_refresh_recency() {
        let mut cache = LruCache::new(2);
        cache.put(1, "a");
        cache.put(2, "b");
        assert_eq!(cache.peek(&1), Some(&"a"));
        // Only a real `get` counts as use, so 1 is still the LRU entry.
        assert_eq!(cache.put(3, "c"), Some((1, "a")));
    }

    #[test]
    fn put_existing_key_refreshes_and_replaces() {
        let mut cache = LruCache::new(2);
        cache.put(1, "a");
        cache.put(2, "b");
        assert_eq!(cache.put(1, "updated"), None);
        assert_eq!(cache.peek(&1), Some(&"updated"));
        // key 1 was refreshed by the overwrite, so key 2 goes instead.
        assert_eq!(cache.put(3, "c"), Some((2, "b")));
    }

    #[test]
    fn capacity_one_keeps_only_the_newest() {
        let mut cache = LruCache::new(1);
        cache.put(1, "a");
        assert_eq!(cache.put(2, "b"), Some((1, "a")));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.peek(&1), None);
        assert_eq!(cache.peek(&2), Some(&"b"));
    }

    #[test]
    fn zero_capacity_never_stores() {
        let mut cache = LruCache::new(0);
        assert_eq!(cache.put(1, "a"), Some((1, "a")));
        assert!(cache.is_empty());
        assert_eq!(cache.get(&1), None);
    }

    #[test]
    fn clear_keeps_the_capacity() {
        let mut cache = LruCache::new(2);
        cache.put(1, "a");
        cache.put(2, "b");
        cache.clear();
        assert!(cache.is_empty());
        assert_eq!(cache.capacity(), 2);
        // The slab and free list were reset, so the cache is still usable and
        // must not think it is already full.
        assert_eq!(cache.put(3, "c"), None);
    }

    #[test]
    fn matches_a_naive_oracle_under_a_deterministic_workload() {
        // Cheap deterministic pseudo-randomness: no dev-dependency, and a
        // failure names the capacity and step, so it reproduces from the seed.
        let mut state: u64 = 0x5eed_1234_abcd_9876;
        let mut next = |m: u32| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((state >> 33) % u64::from(m)) as u32
        };

        for capacity in 1..=4 {
            let mut cache = LruCache::new(capacity);
            let mut naive = Naive::new(capacity);
            for step in 0..2_000 {
                let key = next(8);
                if next(3) == 0 {
                    assert_eq!(
                        cache.get(&key).copied(),
                        naive.get(key),
                        "capacity {capacity}, step {step}: get({key})"
                    );
                } else {
                    let value = next(100);
                    assert_eq!(
                        cache.put(key, value),
                        naive.put(key, value),
                        "capacity {capacity}, step {step}: put({key}, {value})"
                    );
                }
                assert_eq!(
                    cache.len(),
                    naive.entries.len(),
                    "capacity {capacity}, step {step}: len"
                );
            }
        }
    }
}
