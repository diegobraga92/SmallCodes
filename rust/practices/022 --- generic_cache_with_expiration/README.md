# 022 · Generic keyed cache with expiration

A capacity-bounded `HashMap` with a TTL, LRU eviction and **time passed in as an argument**. The interesting
parts are not the lookup: they are who owns the clock, what "expired" costs when nobody sweeps, and how you get
LRU order out of a hash map without `unsafe` linked lists.

## Problem

- `Cache<K, V>` holds at most `capacity` entries; inserting past that evicts the least-recently-used.
- Each entry may have a TTL. `now >= expires_at` means expired (half-open), and `ttl = None` means never.
- Every mutating method takes `now: Millis` — the cache owns no clock and spawns no timers.
- `get` marks an entry most-recently-used; `peek` does not. Both hide expired entries.
- Counters for hits, misses, evictions, expirations, skipped queue entries and queue rebuilds.

## Interface

```rust
pub type Millis = u64;

pub struct Stats { pub hits: u64, pub misses: u64, pub evictions: u64,
                   pub expirations: u64, pub stale_slots: u64, pub compactions: u64 }

impl<K: Eq + Hash + Clone, V> Cache<K, V> {
    pub fn new(capacity: usize, default_ttl: Option<Millis>) -> Self;
    pub fn insert(&mut self, key: K, value: V, now: Millis) -> Option<V>;
    pub fn insert_with_ttl(&mut self, key: K, value: V, ttl: Option<Millis>, now: Millis) -> Option<V>;
    pub fn get(&mut self, key: &K, now: Millis) -> Option<&V>;   // bumps recency
    pub fn peek(&self, key: &K, now: Millis) -> Option<&V>;      // does not
    pub fn remove(&mut self, key: &K) -> Option<V>;
    pub fn sweep(&mut self, now: Millis) -> usize;               // reclaim expired slots
    pub fn occupied(&self) -> usize;                             // slots held, expired or not
    pub fn live_len(&self, now: Millis) -> usize;                // usable entries, O(n)
    pub fn iter_lru(&self, now: Millis) -> Vec<(&K, &V)>;        // least recent first
    pub fn stats(&self) -> Stats;
}
```

## Why this design

1. **Time is a parameter, not an ambient resource.** A `Clock` trait would move the same argument one level
   away and still need a stub in every test; `Instant::now()` inside the cache would make expiry untestable
   except by sleeping. Every test in this file drives time by hand, so the whole item runs in microseconds and
   a failure reproduces exactly. `src/main.rs` is the only place a real clock appears, and even there it counts
   events rather than reading `Instant`.
2. **Expiry is lazy, and the API admits it.** `occupied()` (slots held) and `live_len(now)` (usable entries)
   are deliberately two numbers, because an entry that expired at 10 ms still occupies memory at 20 ms. A timer
   that walks the map would need a thread, a `Condvar` and a shutdown path — for a cache. Instead `insert`
   reclaims expired slots it happens to pop, `get` reclaims the key it just proved dead, and `sweep` exists for
   a caller that has an idle moment.
3. **Recency comes from a queue with tombstones.** `HashMap` cannot answer "least recently used". A
   `VecDeque<(K, epoch)>` can: every touch pushes a new pair and leaves the old one behind, and a pair is
   *stale* if the slot's epoch has moved on. Skipping stale pairs is O(1) amortised, and the alternative — an
   intrusive doubly linked list — is precisely the thing that needs `unsafe` in Rust (item 048 is the item
   that pays that price on purpose).
4. **`get` vs `peek` is a real API decision.** A `&self` `get` that bumps recency needs interior mutability
   (`Cell`, or the cache wrapped in a `Mutex`), which would make concurrent readers serialise on writes they
   did not ask for. Splitting the methods keeps `peek` usable behind `&self` and makes the mutation visible in
   the signature. The cost is that a `&mut` borrow is exclusive: `let v = cache.get(...)` holds the cache for
   as long as `v` lives.
5. **`now + ttl` saturates.** `now = u64::MAX - 5` with a 1000 ms TTL must not wrap to "expired 995 ms ago".
   `saturating_add` makes the worst case "expires at the end of time", and a test pins it.
6. **`capacity == 0` has no special case.** Eviction runs `while slots > capacity`, so a zero-capacity cache
   inserts its entry and immediately evicts it. That is the right behaviour for "cache disabled by config",
   and it comes out of the loop rather than from a branch somebody has to remember.
7. **The queue is bounded by compaction, not by hope.** Replacements leave tombstones and never evict, so a
   single hot key re-inserted 500 times would grow the queue forever; `maybe_compact` rebuilds it from the map
   once it exceeds `4 * capacity + 8`. Both regimes are tested separately, because they behave differently:
   eviction is self-limiting (one pop per push) and replacement is not.

## Complexity

| operation | time | space |
|---|---|---|
| `insert` / `get` / `peek` / `remove` | O(1) expected | O(1) amortised (a tombstone per touch) |
| eviction | O(1) amortised — each queue entry is popped once | — |
| `maybe_compact` | O(n log n) every `4 * capacity` touches → O(log n) amortised | O(n) transient |
| `sweep` | O(n log n) (retain + rebuild) | O(n) transient |
| `live_len` | O(n) — no sweeping inside `&self` | — |
| total space | ≤ `capacity` slots + ≤ `4 * capacity + 8` queue entries | — |

The honest cost: a cache with heavy *replacement* traffic pays an O(n log n) rebuild every ~`4 * capacity`
touches. That is the price of using a queue instead of a linked list, and it is why real implementations
(`lru`, `moka`) reach for `unsafe` intrusive lists or sharded maps once they outgrow this size.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `Instant::now()` inside the cache | TTL tests need `sleep`, and become slow and flaky | the design: every method takes `now` |
| Half-open boundary wrong way (`now > expires_at`) | an entry survives exactly one tick too long | `expiry_boundary_is_half_open` |
| `now + ttl` without `saturating_add` | a huge TTL wraps and the entry is instantly expired | `no_ttl_never_expires_and_overflow_saturates` |
| Sweeping on every insert | O(n) per insert, and the cache is useless under load | the design: reclaim only what eviction already popped |
| Treating `occupied()` as the live count | capacity accounting drifts as entries expire | `occupied_counts_slots_and_live_len_counts_usable_entries` |
| Evicting on `peek` | a metrics scrape reorders eviction and evicts the wrong key | `peek_does_not_change_the_eviction_order` |
| Keeping a per-key queue entry without an epoch | the old entry evicts a *live* key when it reaches the front | `a_stale_queue_entry_is_skipped_not_evicted` |
| Never compacting the queue | unbounded memory growth from tombstones alone | `repeated_replacement_compacts_the_queue` |
| Special-casing `capacity == 0` with a panic | a config of zero takes the process down | `zero_capacity_retains_nothing` |
| `insert` not returning the replaced value | callers cannot log a cache overwrite | `replacing_a_key_returns_the_old_value_and_does_not_grow_the_cache` |

## Follow-ups

- **Concurrent reads.** Wrap in `RwLock` and watch `get` collapse back to a write lock; then try a sharded map
  (16 locks keyed by hash) and measure the contention drop. Item 037's atomics are the other half of that
  story.
- **Size-aware capacity** (`capacity` in bytes rather than entries), which needs `V: Weigh` and eviction that
  can evict several entries for one insert.
- **TTL wheel** instead of `sweep`: bucket expiries by `expires_at / granularity` so reclamation is O(1) per
  expired entry with no scan. This is what Redis's active expiry cycle does, and it is the natural sequel to
  the lazy model here.

## Drills

**S07 · Hash maps, capacity and eviction.** Exercise: change `maybe_compact`'s threshold to `2 * capacity`
and find the test that starts failing (the queue bound in `repeated_replacement_compacts_the_queue`), then
explain why `+ 8` is there at all (small capacities: `4 * 1 + 8` keeps the first few dozen touches from
triggering a rebuild per insert). Then make `get` take `&self` and write down what had to change.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. It is the Rust counterpart of
the C++ item of the same number, but shares no code with it — the C++ version can use an intrusive list because
the language allows it, and this one cannot, which is the point of keeping both. Written for this item: the
injected-`now` API, the epoch-and-tombstone queue with compaction, the split `get`/`peek`, the `Stats` counters,
and the fourteen tests.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
