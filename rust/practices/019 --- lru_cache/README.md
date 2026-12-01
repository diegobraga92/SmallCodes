# 019 — LRU cache with O(1) `get`/`put`

## Problem

Implement a fixed-capacity cache that evicts the *least recently used* entry when a new key
arrives at capacity. Both `get` and `put` must be O(1) — a "scan for the oldest entry"
solution is the one being screened out. "Used" means `put` or `get`; an overwrite counts as
a use and moves the key to the front.

The interesting part is not the API, it is the invariant: **every key in the map is in the
recency list exactly once, the list is ordered by recency, and `head`/`tail` agree with the
links.** Almost every buggy LRU is a broken invariant that survives most of its tests.

## Interface

```rust
let mut cache = LruCache::new(3);

cache.put(1, "a") -> Option<(K, V)>   // the pair evicted to make room, if any
cache.get(&1)     -> Option<&V>       // marks 1 most-recently-used
cache.peek(&1)    -> Option<&V>       // never changes recency
cache.len()       -> usize
cache.capacity()  -> usize
cache.is_empty()  -> bool
cache.clear()                         // keeps the capacity
```

`put` returning the *evicted pair* rather than nothing is the deliberate part: a cache in
front of a file handle, a transaction or a metric buffer has to be told what left so it can
flush or close it. `None` therefore means "stored, nothing evicted" — including the
overwrite case, where the old value is dropped rather than reported.

## Why this design

Four decisions, each with the alternative that was rejected:

1. **A slab of nodes plus a map from key to slot index**, instead of `Rc<RefCell<Node>>`.
   The `Rc` version is the one people write first: it needs `Weak` back-links or the cycle
   keeps every node alive, and each operation pays refcount traffic. Slot indices are plain
   `usize`, are `Copy`, and cannot dangle — the `Vec` owns the node, the map owns an index
   into it. Rejected alternative: raw `*mut Node` links, which are genuinely faster but put
   the item's weight on pointer discipline instead of on the cache's invariant.
2. **`&mut self` on `get`, not interior mutability.** An LRU mutates on read, which is why
   the `HashMap`-shaped signature does not fit. `RefCell`/`Mutex` would allow `&self`
   lookups, but then `get` could not return `&V` tied to the receiver (it would have to
   clone or return a guard), and the lock cost would be paid by a structure that is usually
   owned by one thread anyway. Making the mutation visible is the point.
3. **`K: Clone`, with the key stored twice** (once in the map for hashing, once in the node
   so eviction can report it). The alternative is `Rc<K>` keys, which removes the clone but
   changes the public key type and adds a refcount bump to every lookup; or `hashbrown`'s
   raw-entry API, which removes the bound at the cost of another dependency. For a 30-minute
   item, the clone is the honest trade.
4. **No dependency.** `lru`, `linked-hash-map` and `hashlink` all solve this. Delegating
   would make the code shorter and teach nothing, and it hides the invariant that the tests
   below are actually about.

## Complexity

| operation | time | space |
|-----------|------|-------|
| `get`, `peek`, `put`, `len`, `clear` | O(1) expected | O(1) |
| cache as a whole | — | O(capacity) |

Hashing is the only non-constant factor: O(1) expected, O(n) worst case when an attacker
chooses the keys and can force collisions — the reason a production cache uses SipHash (the
`std` default) rather than a fast non-cryptographic hasher when keys come from outside.

## What breaks

- **Capacity 0.** A naive `if len == capacity { evict() }` evicts from an empty cache and
  panics on the `unwrap`. Here it means "cache disabled": every `put` returns the value
  straight back and nothing is stored, which is what a config-driven size of 0 should mean.
- **`peek` used as `get`.** Introspection ("what would be evicted next?") must not rewrite
  the order; mixing them up is a silent performance bug, so both exist and both are tested.
- **Overwrite ≠ eviction.** Replacing a value returns `None`; a caller that must observe the
  old value has to take it out first. Asserted in
  `put_existing_key_refreshes_and_replaces`.
- **A recycled slot that is still linked.** This was a real bug here: eviction took the node
  out of the slab without unlinking it, so `tail` pointed at a dead slot and a later eviction
  reported a live entry. Every hand-written test passed; the oracle test failed at capacity
  2, step 4. It exists because unit tests only cover the cases you thought of.
- **Keys whose `Hash`/`Eq` disagree**, or that are mutated while cached (impossible through
  this API — `get` hands out `&V` only — but a `K` with interior mutability would corrupt
  the map silently).

## Follow-ups

1. **`get_or_insert_with(&mut self, key: K, f: impl FnOnce() -> V)`** — the API callers
   actually want (memoisation). The subtlety: `f` must not run while the cache is mid-update,
   and must not be able to re-enter it.
2. **Flush-on-evict without reentrancy.** The evicted pair is already returned; a callback
   would have to run after the borrow ends, which is why returning it beats calling out.
3. **TTL beside recency** — see `021 --- ttl_kv_store`: now there are two eviction reasons
   (capacity, expiry) and `get` must handle "found but stale".
4. **Sharded or locked variant** — see `029`/`030`: the slab indices make `Mutex<LruCache>`
   trivial and sharding straightforward, which is the practical answer long before a
   lock-free list.

## Drills

[`D01`](../../README.md#d01--unsafe-free-o1-lru) (complexity and data-structure tradeoffs) in
[§5](../../README.md#5-theory-drills).

## Provenance

Lifted from the original `mini_lru` sketch, which used `linked-hash-map` and verified itself
with `println!`-and-`assert` inside `main`. The dependency is gone, the invariant moved into
the type's documentation, the six ad-hoc checks became eight named tests plus a randomised
oracle comparison, and the demo shrank to a five-line eviction trace.
