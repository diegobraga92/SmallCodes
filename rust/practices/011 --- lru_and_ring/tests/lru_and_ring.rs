use lru_and_ring::{LruCache, RingBuffer};

#[test]
fn lru_evicts_least_recently_used() {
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
fn lru_updates_existing_in_place() {
    let mut cache = LruCache::new(2);
    cache.put(1, "one");
    cache.put(1, "uno");
    assert_eq!(cache.get(&1), Some("uno"));
    assert_eq!(cache.len(), 1);
}

#[test]
fn ring_buffer_fills_then_overwrites() {
    let mut ring = RingBuffer::new(3);
    ring.push(1);
    ring.push(2);
    assert_eq!(ring.len(), 2);
    assert_eq!(ring.snapshot(), [&1, &2]);
    ring.push(3);
    ring.push(4); // overwrites 1
    assert_eq!(ring.len(), 3);
    assert_eq!(ring.snapshot(), [&2, &3, &4]);
    assert!(!ring.is_empty());
}
