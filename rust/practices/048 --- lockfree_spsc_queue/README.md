# 048 · Lock-free SPSC queue

The one lock-free structure you can hold in your head: two indices, two atomics, a ring of `MaybeUninit<T>`, and four
`unsafe` blocks with a `SAFETY:` note each. The value of the item is not the code (60 lines) but the reasoning:
**which** four orderings are required, **why** `T: Send` is the right bound, and **how** the drop count stays exact.

## Problem

- `SpscQueue::with_capacity(n)` — `n` a non-zero power of two; one producer thread, one consumer thread.
- `push(value) -> Result<(), T>` returns the value back when full (the caller decides to block, retry or drop).
- `pop() -> Option<T>`; `len()`, `is_empty()`, `capacity()`.
- No allocation after construction, no locks, no spinning inside the queue.
- `Send` when `T: Send`; `Drop` drops **exactly** the items held, never the whole buffer.

## Interface

```rust
pub struct SpscQueue<T> { /* slots: Box<[UnsafeCell<MaybeUninit<T>>]>, mask, head, tail */ }

unsafe impl<T: Send> Send for SpscQueue<T> {}
unsafe impl<T: Send> Sync for SpscQueue<T> {}

impl<T> SpscQueue<T> {
    pub fn with_capacity(capacity: usize) -> Self;
    pub fn capacity(&self) -> usize;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn push(&self, value: T) -> Result<(), T>;
    pub fn pop(&self) -> Option<T>;
}
impl<T> Drop for SpscQueue<T>;
```

## Why this design

1. **`&self` for both ends, which is why `unsafe` appears at all.** The producer and the consumer share one `&queue`;
   neither owns the slots exclusively. Safe Rust has no way to say "these two `&self` methods never touch the same
   slot", so the claim is written down in a `SAFETY:` comment and enforced by the index protocol. The alternative is
   `Mutex<VecDeque>` (item 030): safe, and a lock acquisition per operation.
2. **Only the producer writes `tail`, only the consumer writes `head`.** That is what makes `store` sufficient (no
   `fetch_add`, no CAS, no retry loop) and what makes the whole thing correct with two threads. As soon as a second
   producer exists, this design is wrong — and the type name says so.
3. **Four orderings, and each one has a job:**
   - `tail.load(Relaxed)` in `push`: the producer reads its own store — no synchronisation needed.
   - `head.load(Acquire)` in `push`: it must observe the consumer's `Release` store before reusing a slot.
   - `tail.store(Release)` in `push`: publishes the slot's contents to the consumer.
   - `tail.load(Acquire)` in `pop`: pairs with that release, so the value read out is fully initialised.
   Downgrading any `Acquire`/`Release` to `Relaxed` compiles, passes a single-threaded test, and breaks on a real
   multi-core machine — which is why the reasoning is in comments rather than in a commit message.
4. **`MaybeUninit` plus a manual `Drop` gives an exact drop count.** A `Vec<Option<T>>` would be safe and would carry
   a tag per slot; `MaybeUninit` initialises only occupied slots, and `Drop` walks `[head, tail)` — a queue holding
   three of eight items drops three. `dropping_the_queue_drops_only_the_items_it_holds` measures that with a drop
   counter, because a `Drop` impl is exactly the kind of code nobody notices is wrong until it is a double free.
5. **The mask replaces the wrap-around branch.** Indices are monotonic `usize` counters masked with `capacity - 1`;
   "full" is `tail.wrapping_sub(head) == capacity`, which stays correct when the counters overflow (after 2^64 pushes,
   i.e. never, but a `%` on a non-power-of-two would be a hidden division in the hot path).
6. **`push` returns `Err(value)` rather than spinning or dropping.** A lock-free queue cannot block (there is no lock
   to release), so blocking would be a spin loop inside the library; and silently dropping would lose data. Returning
   the value makes the caller choose: `030`'s `Condvar` for backpressure, `042` for a retry, `037` for a counter that
   drops on purpose.
7. **`T: Send`, not `T: Sync`.** Ownership of a `T` moves between threads and no `&T` ever crosses one, so `Send` is
   exactly the requirement. Requiring `Sync` would reject payloads containing a `Cell`, which are perfectly safe to
   move.

## Complexity

| operation | time | space |
|---|---|---|
| `push` / `pop` | O(1): two atomic loads, one store, one slot write | O(1) |
| `with_capacity(n)` | O(n) — one allocation, no per-slot initialisation of `T` | O(n × size_of::<T>()) |
| `len` | O(1) | — |
| whole transfer of n items | O(n), no lock acquisitions | — |

Measured in the demo: 1 000 000 items through this queue in **~3.8 ms** versus **~11.2 ms** through `std::mpsc` on the
same machine. `mpsc` is a different structure (multi-producer, allocating blocks), so the comparison is about order of
magnitude, not a benchmark — the point is that the lock and the allocation are what the 3× represents.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `Relaxed` on `tail`'s publishing store | the consumer reads a half-written slot: torn data, no compiler error | the `SAFETY`/ordering notes |
| `Relaxed` on `head` in `push` | the producer overwrites a slot the consumer is still reading | same |
| A second producer | two threads writing `tail`: lost items, aliased slots | the type name + docs (SPSC only) |
| `Vec<Option<T>>` and `mem::take` in `pop` | safe, but pays a tag per slot and an extra branch | the design: `MaybeUninit` |
| Forgetting the manual `Drop` | every held slot leaks: no double free, just silence | `dropping_the_queue_drops_only_the_items_it_holds` |
| Dropping the whole buffer in `Drop` | double free of the slots already popped (or UB) | same test |
| `% capacity` instead of `& mask` | a division in the hot path, and a non-power-of-two aliasing bug | `a_non_power_of_two_capacity_is_refused` |
| Spinning inside `push` | a library that hides a livelock | `a_full_queue_returns_the_item` |
| `unsafe impl Send` without `T: Send` | a `Rc` crosses threads: use-after-free | the bound on both impls |

## Follow-ups

- **Miri**: `cargo +nightly miri test` is the tool that finds the data race this design is one ordering change away
  from. It is not installed in this offline environment (`cargo-miri` needs a component download), so the ordering
  argument here rests on the `SAFETY` notes and item 017's lab — run it there before trusting this code.
- **A blocking wrapper**: item 030's `Condvar` around this queue, so a full queue parks the producer instead of
  returning `Err`. That is the production shape (`crossbeam::channel`), and the interesting part is waking the *other*
  side only.
- **MPMC**: a Vyukov bounded queue (per-slot sequence numbers, CAS on both ends). It is four times the code, needs
  two more orderings, and is the point at which "I can hold this in my head" stops being true — which is why the
  standard advice is to use a crate.

## Drills

**X02 · Atomics and memory ordering; X06 · `unsafe` and `SAFETY` proofs.** Exercise: change the `head.load(Acquire)` in
`push` to `Relaxed`, run `the_ring_wraps_without_corrupting_order` (it still passes), and then explain exactly which
interleaving makes it fail on a weakly-ordered CPU. Then install Miri and run `items_are_dropped_exactly_once_across_threads`
under it — twice, because a race is not deterministic.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row, and the C++ counterpart of this
number is the same ring with `std::atomic` — the reasoning transfers one-to-one, which is the point of keeping both.
Written for this item: the monotonic-index masking, the four documented orderings, the `MaybeUninit` ring with the
exact `Drop`, and the nine tests including the two cross-thread drop-count checks.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
