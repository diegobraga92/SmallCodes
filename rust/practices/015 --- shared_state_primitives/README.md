# 015 — Rc/RefCell vs Arc/Mutex, chosen deliberately

## Problem

Show the same shared mutable structure built on both pairs of primitives, and make the trade
explicit rather than deciding it by habit. `Rc<RefCell<Vec<String>>>` and
`Arc<Mutex<Vec<String>>>` can express *the same* API; they differ in cost, in failure mode, and
in whether the type can cross a thread at all.

## Interface

```rust
pub trait SharedLog {                       // object-safe on purpose
    fn record(&self, entry: &str);
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool { self.len() == 0 }
    fn snapshot(&self) -> Vec<String>;      // a copy, so the guard is not held
}

LocalLog::new()  / .clone()  / .shares_buffer_with(&other) -> bool
ThreadLog::new() / .clone()  / .shares_buffer_with(&other) -> bool
```

## Why this design

1. **One trait, two implementations, one test suite.** `check_contract` is generic over
   `SharedLog`, so both types are verified by *identical* assertions. If a behaviour cannot be
   expressed for both, that is a real API difference and the suite should not hide it.
2. **`snapshot() -> Vec<String>` rather than a guard.** Returning `Ref<'_, Vec<_>>` or
   `MutexGuard<'_, Vec<_>>` would leak the choice of primitive through the public API — the
   signatures could not match, and holding a guard across user code invites deadlocks or
   panics. The copy is O(n) and paid only when a caller wants all entries.
3. **`Rc<RefCell<_>>` where threads are not involved.** Non-atomic refcount, no locking, and
   readers can coexist. The moment the type must be `Send`, this becomes *unrepresentable*
   rather than merely slow — a compile error, which is the best kind of guardrail.
4. **Poison recovery in `ThreadLog`.** `Mutex::lock` returns `Err` forever after a panicking
   holder. For an append-only log the buffer is still a valid `Vec`, so `PoisonError::into_inner`
   is correct and tested: one dead writer must not brick the log. The stricter alternative —
   propagate the `Err` — makes every future write fail, which turns a local bug into an outage.
5. **Failure modes are tested, not described.** `local_log_panics_instead_of_blocking` pins the
   `RefCell` panic; `a_poisoned_thread_log_still_yields_its_data` pins the recovery. Neither is
   "documented behaviour you have to trust".

## Complexity

| | `Rc<RefCell<_>>` | `Arc<Mutex<_>>` |
|---|---|---|
| `clone` | one non-atomic increment | one atomic increment |
| `record` | O(1) amortised + borrow flag | O(1) amortised + lock/unlock |
| `snapshot` | O(n) copy | O(n) copy while holding the lock |
| contention | none | blocks (and blocks writers during `snapshot`) |

## What breaks

- **`LocalLog` is `!Send`.** It cannot be moved to a thread or stored in a `static`; that is the
  design, not a limitation to work around.
- **Nested borrows panic.** `first_and_append` shows it: no compiler help, just a run-time
  error. In `ThreadLog` the equivalent mistake deadlocks instead — strictly worse, because
  nothing tells you why.
- **Poison recovery is a judgement call.** It is right for a `Vec` append log; it would be
  wrong for an invariant-preserving structure that a panic may have left half-updated.
- **`snapshot` blocks writers.** Taking a full copy under the lock is O(n) with the mutex held;
  a sharded or copy-on-write log (`Arc<RwLock<Vec<_>>>` + `make_mut`) is the next step.

## Drills

[`S08`](../../README.md#s08--arcmutex-vs-arcatomic-vs-rwlock-measured),
[`W06`](../../README.md#w06--stack-heap-box-rcrefcell) in [§5](../../README.md#5-theory-drills).

## Provenance

New item. The seed was two unrelated examples (a `Rc<RefCell>` graph and a `Arc<Mutex>` counter)
that never appeared side by side; the comparison table, the shared contract suite and the poison
test are new.
