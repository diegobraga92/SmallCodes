# 021 — TTL key-value store

## Problem

An in-memory key-value map where a value can carry a deadline. Two questions decide the
design: *where* expiry happens (on read, or in a background sweep) and *how you test it*
without sleeping for the TTL.

## Interface

```rust
KvStore::new()
.set(key: impl Into<String>, value: impl Into<String>)          // no deadline
.set_with_ttl(key, value, Option<Duration>)
.set_with_ttl_at(now: Instant, key, value, Option<Duration>)     // testable form
.get(&mut self, key: &str)  -> Option<&str>                      // None when expired
.get_at(now: Instant, key)  -> Option<&str>
.delete(&mut self, key)     -> bool                              // true iff a live value went
.delete_at(now, key)        -> bool
.prune_expired(now)         -> usize                             // how many were dropped
.len() / .is_empty()
```

## Why this design

1. **Lazy expiry, and therefore `&mut self` on reads.** `get` checks the deadline and removes
   the entry it was about to return, so it needs exclusive access. The alternative — a reaper
   thread — lets reads take `&self` but needs a lock and a background task; the third option,
   `Rc<RefCell<_>>`, keeps the API but loses `Send` and turns a double borrow into a runtime
   panic. For a single-threaded store, lazy plus `prune_expired` is the cheapest correct shape.
2. **Time is a parameter.** `get_at` / `set_with_ttl_at` take an `Instant`; the convenience
   methods pass `Instant::now()`. This is the whole testability story: the original verified a
   100 ms TTL with `sleep(150 ms)` — slow, and flaky on a loaded machine. Now the boundary is
   checked exactly (`now + 99 ms` → present, `now + 100 ms` → gone) in microseconds.
   Rejected alternative: a `Clock` trait — same determinism, more machinery, and it infects the
   type parameter list.
3. **`impl Into<String>` for keys and values.** Rust has no overloading, so this is the only way
   to accept both `&str` and `String` without forcing a copy at every call site. Taking `&str`
   would copy for owned input; taking `String` would force `.to_string()` on every literal.
4. **`Instant`, not `SystemTime`.** A deadline is a duration from *now*, not a wall-clock date:
   `Instant` is monotonic, so an NTP correction or a manual clock change cannot make entries
   expire early or live forever. The cost is that deadlines cannot be persisted — see below.

## Complexity

| | |
|---|---|
| `set`, `get`, `delete` | O(1) expected (hash lookup) |
| `prune_expired` | O(n) over all entries |
| space | O(keys) — expired-but-unread keys included, until pruned |

## What breaks

- **A plain `set` over a TTL key clears the deadline.** Easy to forget, and the test
  (`a_plain_set_clears_an_existing_deadline`) pins it: the second write carries no deadline,
  so the value must not expire at the old one.
- **`delete` on an expired key returns `false`.** The caller asked whether a *live* value was
  removed. The entry is still reclaimed, so a double `delete` does not leak.
- **`len()` counts corpses.** Lazy expiry only cleans what is read, so a write-mostly store
  grows until `prune_expired` runs. That is the price of not having a reaper, and it is a
  metric worth exporting.
- **A zero-length TTL is expired immediately.** `now >= deadline` makes `Duration::ZERO` expire
  at the same instant it was written — the boundary convention, tested.
- **Deadlines cannot be serialised.** `Instant` has no meaning across processes; persisting a
  TTL store means storing a wall-clock deadline and accepting clock jumps.
- **Not thread-safe.** One store per thread, or wrap it — the `&mut self` API makes that a
  deliberate decision rather than an accident.

## Follow-ups

1. **A reaper** (`tokio::time::interval` calling `prune_expired(Instant::now())`) so memory is
   reclaimed without a reader, and a test with a paused clock.
2. **Concurrency** — `Arc<RwLock<KvStore>>`, then sharded locks, then the ring-buffer limiter
   pattern from `043`.
3. **Size-bounded eviction** on top of TTL — see `019 --- lru_cache`; a cache with both limits
   is what "TTL cache" usually means in production.
4. **Persistence**: append-only log plus a wall-clock deadline, with the clock-jump semantics
   written down.

## Drills

[`S07`](../../README.md#s07--generic-cache-and-coherence) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original was a 132-line `main` with five `println!`-and-`assert` blocks, including two
`sleep(150 ms)` calls to prove expiry. The API also took `String` everywhere and returned
`&String`. It is now `impl Into<String>`, `&str` on read, `Instant` as a parameter, with
`prune_expired`, `Default`, and nine tests that finish in microseconds instead of a third of a
second.
