# 034 — Idempotency store

**Time:** 45 min · **Topics:** idempotency keys, TTL, request fingerprints, retries

## Problem

Implement an in-memory idempotency store with a deterministic clock passed as
`now_ms` in `src/lib.rs`.

Required public API:

```rust
pub enum IdempotencyOutcome<V> { Fresh(V), Replayed(V) }
pub enum IdempotencyError { EmptyKey, FingerprintMismatch(String) }

pub struct IdempotencyStore<V> { /* ... */ }

impl<V: Clone> IdempotencyStore<V> {
    pub fn new(ttl_ms: u64) -> Self;
    pub fn execute<F: FnOnce() -> V>(
        &mut self,
        key: &str,
        fingerprint: &str,
        now_ms: u64,
        handler: F,
    ) -> Result<IdempotencyOutcome<V>, IdempotencyError>;
    pub fn sweep(&mut self, now_ms: u64) -> usize;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
}

impl<V> IdempotencyOutcome<V> {
    pub fn is_replayed(&self) -> bool;
    pub fn into_response(self) -> V;
}
```

Semantics:

- Blank/whitespace-only keys return `IdempotencyError::EmptyKey` without
  calling the handler.
- On a fresh key, call `handler` once, store its response plus a fingerprint
  and `expires_at_ms = now_ms.saturating_add(ttl_ms)`, and return
  `Fresh(response)`.
- On a live key with the same fingerprint, return `Replayed(stored_response)`
  without calling the handler.
- On a live key with a different fingerprint, return
  `FingerprintMismatch(key)` without calling the handler and without
  overwriting the stored response.
- An entry is expired when `now_ms >= expires_at_ms`; executing with an
  expired key behaves like a fresh request and replaces the entry.
- `sweep(now_ms)` removes all expired entries and returns the removed count.
- `len()` counts stored entries (expired ones remain until overwritten or
  swept).

## Follow-ups

- Why reject a reused key with a different payload instead of overwriting?
- How would you make the execute path atomic under concurrent requests?
- What should be stored when the handler fails, and why?
- How would this map to a database `UNIQUE` constraint and a TTL column?
- What happens if the response is stored before the side effect commits?

## Run

```sh
cd "rust/practices/034 --- idempotency_store"
cargo test --offline
```

## Reference

The reference implementation and its tests live in `solution/`; attempt the exercise before looking at them.
