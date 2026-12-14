//! A least-recently-used cache. Recency is a monotonic tick indexed by a
//! `BTreeMap`, so eviction finds the minimum in O(log n) without scanning.

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

/// Least-recently-used cache.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evicts_least_recently_used() {
        let mut cache = LruCache::new(2);
        cache.put("a", 1);
        cache.put("b", 2);
        assert_eq!(cache.get(&"a"), Some(1)); // touch a, so b is now LRU
        cache.put("c", 3); // evicts b
        assert_eq!(cache.get(&"b"), None);
        assert_eq!(cache.get(&"a"), Some(1));
        assert_eq!(cache.get(&"c"), Some(3));
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn updates_existing_in_place() {
        let mut cache = LruCache::new(2);
        cache.put(1, "one");
        cache.put(1, "uno");
        assert_eq!(cache.get(&1), Some("uno"));
        assert_eq!(cache.len(), 1);
        assert!(!cache.is_empty());
    }
}
