//! Demo: a cache driven by a fake clock, so the run is identical every time.

use generic_cache_with_expiration::Cache;

fn main() {
    // A real program would pass `Instant`-derived milliseconds here. The demo counts events, which
    // is the point: time is an argument, so the cache can be exercised without sleeping.
    let mut now = 0u64;
    let mut cache: Cache<&str, &str> = Cache::new(3, Some(100));

    let script = [
        (0u64, "insert", "GET /users/1", "Ana"),
        (0, "insert", "GET /users/2", "Gil"),
        (10, "insert", "GET /users/1", "Ana (cached)"),
        (20, "get", "GET /users/1", ""),
        (30, "insert", "GET /orders/9", "order 9"),
        (40, "get", "GET /users/2", ""),
        (150, "get", "GET /orders/9", ""),
        (150, "get", "GET /users/1", ""),
    ];

    for (at, what, key, value) in script {
        now = at;
        match what {
            "insert" => {
                let replaced = cache.insert(key, value, now);
                println!("{now:>4}ms  insert {key:<14} -> {value:<14} (replaced: {replaced:?})");
            }
            _ => {
                let hit = cache.get(&key, now).copied();
                println!("{now:>4}ms  get    {key:<14} -> {hit:?}");
            }
        }
    }

    println!(
        "\noccupied slots: {}  live: {}",
        cache.occupied(),
        cache.live_len(now)
    );
    println!("LRU order (least recent first): {:?}", cache.iter_lru(now));
    println!("stats: {:?}", cache.stats());
}
