# 014 — Interior-mutability cache (get_or_init)

## Problem

Memoise a pure function behind `&self`, so callers can share one cache without threading
`&mut` through every function that reads a value. `RefCell` makes that possible and charges
for it in run-time borrows — the item is about paying that price knowingly.

## Interface

```rust
FnCache::new(compute: F) -> FnCache<K, V, F>            // F: Fn(&K) -> V
.get(&self, key: &K) -> Ref<'_, V>                      // the guard travels with the value
.get_cloned(&self, key: &K) -> V                        // V: Clone, releases the guard
.insert(&self, key: K, value: V) -> Option<V>           // panics if a Ref is alive
.clear(&self)
.len(&self) / .is_empty(&self) / .calls(&self) -> usize // calls = compute invocations

OnceInit::new() / .get_or_init_with(&self, FnOnce() -> T) -> &T / .is_ready(&self)
```

## Why this design

1. **`Ref<'_, V>` instead of `&V`.** A `&self` method cannot return a reference into its own
   `RefCell` without keeping the guard; `Ref::map` projects the guard onto the single entry.
   The alternatives were to return `V: Clone` (extra copy per hit, and fails for non-`Clone`
   values) or to leak by `Box::leak` (unbounded). The guard is the honest choice, and
   `get_cloned` is the explicit opt-out for callers that just want the value.
2. **`Cell<usize>` for the call counter.** Putting it inside the map's `RefCell` would make
   *reading a statistic* fail whenever a value guard is alive. A separate `Cell` cannot
   conflict with the map borrow, so `calls()` always works.
3. **`contains_key` and `insert` take separate borrows.** Holding one `borrow()` while asking
   for `borrow_mut()` is the classic `RefCell` panic; the guard from `contains_key` is dropped
   at the end of the condition. Test `memoisation_survives_an_unrelated_insert` covers the
   interleaving, and `mutating_while_a_ref_is_alive_panics` pins the panic that remains.
4. **`compute` must be pure.** No borrow is held during the call, so re-entering `get` from
   inside `compute` does not panic — it recurses forever. Documented rather than prevented:
   detecting it needs a re-entrancy flag, which costs a write on every miss.
5. **`OnceLock` for the one-shot case.** It returns `&T` (no guard type) because its guard is
   internal: once written, the value never moves or clears, so a shared borrow is sound *and*
   the type is `Sync`. `FnCache` is deliberately not: `RefCell` buys cheapless borrowing at the
   price of `!Sync`.

## Complexity

| | |
|---|---|
| `get` hit | O(1) expected (hash lookup) + guard construction |
| `get` miss | O(1) + `compute` |
| `clear`, `len`, `calls` | O(n) / O(1) / O(1) |
| space | O(keys), never evicted — this is a memo table, not an LRU |

## What breaks

- **Mutating while a value is borrowed panics.** Not a compile error: `RefCell` cannot see the
  future. It is tested with `#[should_panic(expected = "already borrowed")]` so the behaviour
  is pinned rather than folklore.
- **A panicking `compute` does not poison the cache.** The counter has already been bumped, so
  `calls()` over-reports by one after a panic. Acceptable for a memo table; a poisoned-lock
  design would instead refuse all later access.
- **`FnCache` is `!Sync`.** It cannot be shared across threads. That is the trade for having no
  atomic on the fast path; the `OnceInit` half shows what the `Sync` version costs.
- **No eviction.** Memory grows with the key space; item 010's LRU is the bounded alternative.

## Drills

[`W06`](../../README.md#w06--stack-heap-box-rcrefcell) in [§5](../../README.md#5-theory-drills).

## Provenance

New item. Built to contrast `RefCell` with `OnceLock`: both give `&self` mutation, but only the
lock-based one can hand out `&T` and cross a thread boundary. Seven tests, one of them a
`\[should_panic\]` documenting the borrow rule, and one an 8-thread `OnceLock` race.
