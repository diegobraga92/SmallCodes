//! Demo: prints the eviction trace, so the recency order is visible without a
//! test harness. The behaviour itself is pinned down by the tests in `lib.rs`.

use lru_cache::LruCache;

fn main() {
    let mut cache = LruCache::new(3);
    for (key, value) in [(1, "one"), (2, "two"), (3, "three")] {
        cache.put(key, value);
    }

    // why: touching key 1 makes it the most recently used entry, so key 2 --
    // not key 1 -- becomes the eviction candidate.
    cache.get(&1);
    println!("put(4) evicted {:?}", cache.put(4, "four"));

    println!(
        "len={} peek(2)={:?} peek(1)={:?}",
        cache.len(),
        cache.peek(&2),
        cache.peek(&1)
    );
}
