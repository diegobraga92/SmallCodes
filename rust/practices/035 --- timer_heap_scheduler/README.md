# 035 · Timer heap scheduler (schedule / cancel / expire)

A timer wheel on a binary heap, where **time is advanced by hand**. The design questions are the heap key (which
must not include the payload), what cancellation costs (tombstones, not deletion), and how a runtime asks "when is
the next thing" without lying.

## Problem

- `schedule_in(delay, payload)` / `schedule_at(deadline, payload)` → `TimerId`.
- `cancel(id)` → `false` if the id is unknown or has already fired.
- `advance_to(now)` / `advance_by(delta)` → the timers that became due, in `(deadline, seq)` order.
- `next_deadline()` → the earliest live deadline, or `None`; `pending()` counts live timers only.
- Deadlines saturate; time never rewinds; a past deadline fires on the next advance.

## Interface

```rust
pub type Millis = u64;
pub type TimerId = u64;

pub struct Stats { pub scheduled: u64, pub fired: u64, pub cancelled: u64,
                   pub skipped: u64, pub peak_pending: usize }

impl<T> Scheduler<T> {
    pub fn new(start: Millis) -> Self;
    pub fn now(&self) -> Millis;
    pub fn schedule_in(&mut self, delay: Millis, payload: T) -> TimerId;
    pub fn schedule_at(&mut self, deadline: Millis, payload: T) -> TimerId;
    pub fn cancel(&mut self, id: TimerId) -> bool;
    pub fn advance_to(&mut self, now: Millis) -> Vec<(TimerId, T)>;
    pub fn advance_by(&mut self, delta: Millis) -> Vec<(TimerId, T)>;
    pub fn next_deadline(&mut self) -> Option<Millis>;   // &mut: prunes tombstones to answer
    pub fn pending(&self) -> usize;                      // excludes tombstones
    pub fn compact(&mut self) -> usize;                  // rebuilds without tombstones
    pub fn stats(&self) -> Stats;
}
```

## Why this design

1. **The heap key is `(deadline, seq)` and nothing else.** Payloads are closures, channel senders, futures — none
   of them `Ord`, and none of them meaningful as a tie-break. `impl Ord for Entry<T>` compares the key only, so
   `Scheduler<T>` works for any `T` and equal deadlines fire in scheduling order. Deriving `Ord` would demand
   `T: Ord` and make the fire order depend on the payload, which is a genuinely untestable contract.
2. **`Reverse` for a min-heap.** `BinaryHeap` is a max-heap; wrapping each entry in `Reverse` makes `pop` yield
   the earliest deadline without a custom comparator. Same trick as item 026's merge and item 048's queue: one
   wrapper instead of a `PartialOrd` that has to be right.
3. **Cancellation is lazy, and the tombstones are accounted for.** `cancel` records the id and returns; the entry
   leaves the heap when it reaches the top. Deleting from the middle of a heap means finding the entry (O(n)
   without an index) and repairing the heap (O(log n)) — for a re-armed 10 ms timer that is the entire cost of
   the scheduler. The price is explicit: `pending()` subtracts the tombstones, `compact()` reclaims them,
   `advance_to` compacts when tombstones outnumber live entries, and `next_deadline` prunes as it peeks (hence
   `&mut self`).
4. **`next_deadline` is the primitive a runtime needs.** An event loop blocks until the earliest deadline; if the
   earliest entry is a cancelled tombstone, the loop wakes at the wrong time or spins. Pruning on peek is what
   makes the answer true, and `next_deadline_skips_tombstones` pins it.
5. **Time moves only forward, and only when told.** `advance_to(now < self.now)` returns empty and does not move
   the clock. Silent rewind would make "fires exactly once" unprovable; refusing it turns a caller bug into an
   obvious no-op. `now + delay` saturates, so a 1000 ms timer scheduled at `u64::MAX - 10` is due at `u64::MAX`
   rather than in the past.
6. **Firing is a batch, not a callback.** `advance_to` returns `Vec<(TimerId, T)>`; the caller decides what to do
   with the payload. That keeps the scheduler out of re-entrancy rules (a payload that schedules another timer
   cannot deadlock a callback) and keeps the tests about *order* rather than side effects.
7. **`live` and `cancelled` are separate sets for one reason:** `cancel` must answer "unknown or already fired"
   without scanning the heap, and `pending()` must not count tombstones. Two `HashSet<TimerId>` are cheaper than a
   `HashMap<TimerId, State>` and keep the two questions independent.

## Complexity

| operation | time | space |
|---|---|---|
| `schedule_*` | O(log n) | O(1) |
| `cancel` | O(1) expected | O(1) (a tombstone stays in the heap) |
| `advance_to` | O(k log n) for k timers fired, plus O(n) amortised for compaction | O(k) for the result |
| `next_deadline` | O(t log n) for t tombstones pruned, then O(1) | — |
| `compact` | O(n) | O(n) transient |
| total | — | O(n + tombstones), bounded by amortised compaction |

Amortised: `compact_if_worthwhile` rebuilds when cancelled entries outnumber live ones, so the heap is at most
`2 × pending + 8` after any `advance` — the bound that keeps cancel/re-arm churn from leaking memory.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Key includes the payload | `Scheduler<T>` requires `T: Ord`; equal deadlines order by payload | the manual `Ord` impl |
| Max-heap without `Reverse` | timers fire latest-first | `timers_fire_in_deadline_order` |
| Tie-break missing | equal deadlines fire in heap-sift order: nondeterministic | `equal_deadlines_fire_in_scheduling_order` |
| Deleting from the heap on `cancel` | O(n) per cancel, plus a corrupt heap if the index is stale | `compacting_reclaims_tombstones` |
| Tombstones counted in `pending()` | capacity accounting drifts, `is_empty` lies | `pending never counts tombstones` assertion |
| `next_deadline` returning a tombstone | the runtime sleeps until a timer that will never fire | `next_deadline_skips_tombstones` |
| Never compacting | the heap grows without bound under cancel/re-arm churn | `compacting_reclaims_tombstones` |
| `now + delay` wrapping | a long timer fires immediately | `deadlines_saturate_instead_of_wrapping` |
| Accepting a rewound clock | deadlines silently re-fire or vanish | `advancing_backwards_is_a_no_op` |
| Past deadlines dropped instead of fired | "run asap" timers never run | `a_deadline_in_the_past_fires_on_the_next_advance` |

## Follow-ups

- **Periodic timers** (`reschedule_every`) by re-inserting after each fire; the interesting part is drift — with a
  fixed period the next deadline must be computed from the *scheduled* time, not from `now`, or the timer slides.
- **Hierarchical timer wheel** (the Linux kernel's approach) for O(1) insert/lookup with thousands of timers, at
  the cost of granularity — the honest alternative to this heap once `n` reaches the millions.
- **A real blocking loop**: bind `next_deadline` to `Condvar::wait_timeout` so a producer can wake the loop early.
  That is precisely item 030's queue plus this item, and it is what 052 will assemble.

## Drills

**D04 · Clocks, timers and testable time.** Exercise: make `advance_to` call `Instant::now()` internally instead of
taking `now`, then rewrite every test in this file so they still pass — the only honest answer is `sleep`, which
turns a 12 ms suite into a 20 s one and makes `timers_fire_in_deadline_order` flaky on a loaded machine. Then add
`periodic(period)` and show why the next deadline must be `previous_deadline + period`.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The C++ counterpart of this
number is a watchdog built on a `std::condition_variable` with real sleeps; this version deliberately chooses an
injected clock so the behaviour is testable, which is the difference worth comparing. Written for this item: the
`(deadline, seq)` key with a manual `Ord`, the `live`/`cancelled` pair, the pruning `next_deadline`, and the ten
tests including the 1000-timer sorted-stream check.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
