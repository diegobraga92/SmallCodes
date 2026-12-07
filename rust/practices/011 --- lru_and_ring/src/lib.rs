//! Two fixed-toolkit containers: an LRU cache that evicts the least-recently
//! used entry, and a ring buffer that overwrites the oldest value once full.

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

/// Least-recently-used cache. Recency is a monotonic tick indexed by a
/// `BTreeMap`, so eviction finds the minimum in O(log n) without scanning.
pub struct LruCache<K, V> {
    capacity: usize,
    tick: u64,
    entries: HashMap<K, (V, u64)>,
    recency: BTreeMap<u64, K>,
}

impl<K: Eq + Hash + Clone, V: Clone> LruCache<K, V> {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be positive");
        LruCache {
            capacity,
            tick: 0,
            entries: HashMap::new(),
            recency: BTreeMap::new(),
        }
    }

    fn touch(&mut self, key: &K) {
        self.tick += 1;
        let tick = self.tick;
        if let Some((_, old)) = self.entries.get_mut(key) {
            self.recency.remove(old);
            *old = tick;
        }
        self.recency.insert(tick, key.clone());
    }

    pub fn get(&mut self, key: &K) -> Option<V> {
        let value = self.entries.get(key)?.0.clone();
        self.touch(key);
        Some(value)
    }

    pub fn put(&mut self, key: K, value: V) {
        if self.entries.contains_key(&key) {
            self.entries.get_mut(&key).unwrap().0 = value;
            self.touch(&key);
            return;
        }
        if self.entries.len() == self.capacity {
            // Evict the least-recently used key (smallest tick).
            if let Some((&oldest, _)) = self.recency.iter().next() {
                if let Some(evicted) = self.recency.remove(&oldest) {
                    self.entries.remove(&evicted);
                }
            }
        }
        self.tick += 1;
        let tick = self.tick;
        self.entries.insert(key.clone(), (value, tick));
        self.recency.insert(tick, key);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// A fixed-capacity buffer that overwrites the oldest element when full.
pub struct RingBuffer<T> {
    slots: Vec<Option<T>>,
    next: usize,
    filled: usize,
}

impl<T> RingBuffer<T> {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be positive");
        let mut slots = Vec::with_capacity(capacity);
        slots.resize_with(capacity, || None);
        RingBuffer {
            slots,
            next: 0,
            filled: 0,
        }
    }

    /// Write a value, evicting the oldest if the buffer is already full.
    pub fn push(&mut self, value: T) {
        let cap = self.slots.len();
        self.slots[self.next] = Some(value);
        self.next = (self.next + 1) % cap;
        if self.filled < cap {
            self.filled += 1;
        }
    }

    pub fn len(&self) -> usize {
        self.filled
    }

    pub fn is_empty(&self) -> bool {
        self.filled == 0
    }

    /// Contents oldest-to-newest, accounting for wrap-around once full.
    pub fn snapshot(&self) -> Vec<&T> {
        let cap = self.slots.len();
        let mut out = Vec::with_capacity(self.filled);
        if self.filled < cap {
            for slot in &self.slots[..self.filled] {
                out.push(slot.as_ref().unwrap());
            }
        } else {
            for i in 0..cap {
                let idx = (self.next + i) % cap;
                out.push(self.slots[idx].as_ref().unwrap());
            }
        }
        out
    }
}
