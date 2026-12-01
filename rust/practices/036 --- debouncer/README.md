# 036 · Debouncer

Coalesce a burst of calls into one emission, `window` milliseconds after the last call — with an optional ceiling
so a burst that never ends cannot starve the consumer. No threads, no timers: `tick(now)` is pulled by the caller.

## Problem

- `notify(now)` records a call; it returns `true` when it *opened* a new batch (a leading-edge consumer's signal).
- `tick(now)` returns `Some(Batch { calls, first_at, last_at })` when the batch is due, and `None` otherwise.
- `window = 0` fires on the next tick; the boundary is inclusive (`>= window`, not `>`).
- `with_max_wait(window, max_wait)` forces an emission `max_wait` after the *first* call of a batch.
- `flush()` emits immediately (shutdown path); `deadline()` says when the next emission becomes possible.

## Interface

```rust
pub type Millis = u64;

pub struct Batch { pub calls: u32, pub first_at: Millis, pub last_at: Millis }
impl Batch { pub fn span(&self) -> Millis; }

impl Debouncer {
    pub fn new(window: Millis) -> Self;
    pub fn with_max_wait(window: Millis, max_wait: Millis) -> Self;
    pub fn notify(&mut self, now: Millis) -> bool;
    pub fn tick(&mut self, now: Millis) -> Option<Batch>;
    pub fn flush(&mut self) -> Option<Batch>;
    pub fn pending(&self) -> u32;
    pub fn deadline(&self) -> Option<Millis>;
}
```

## Why this design

1. **Debounce is not throttle.** A throttle fires on a fixed cadence while calls keep arriving (bounded rate,
   dropped calls); a debounce fires once the calls *stop* (bounded quiet, no dropped calls). Search-as-you-type
   wants debounce; a 10 req/s limiter wants throttle. Naming the difference here is cheaper than the review
   comment that would otherwise have to.
2. **Trailing edge makes latency unbounded, and that is the trade, not a bug.** Resetting on every call is the
   mechanism that coalesces a burst. It is also why a keystroke every 20 ms with a 500 ms window never fires: the
   batch only exists after silence. `max_wait` restores an upper bound, measured from the *first* call — both
   policies are tested, and `max_wait_prevents_starvation` conserves the call count to prove nothing is dropped.
3. **Pull, not push.** `tick(now)` means the debouncer owns no thread, no timer and no clock. The caller drives it
   from an event loop (item 035's `next_deadline`), a blocking read with a timeout, or a test. That is why all
   eleven tests here run in microseconds and cannot be flaky, and why this composes with 035 instead of
   duplicating it.
4. **The batch carries its metadata.** `calls`, `first_at`, `last_at` and `span()` let the consumer log "37
   keystrokes over 412 ms" instead of "fired". A debouncer that only says *fire* discards the information that
   makes it debuggable, and the counters cost four bytes.
5. **`deadline()` must agree with `tick()`.** With `max_wait`, the emission happens at whichever comes first —
   silence or the ceiling — so `deadline()` returns the minimum of the two. Returning only `last_at + window`
   would make an event loop sleep past a forced emission (a silent stall in the UI).
6. **Arithmetic saturates, and time may go backwards.** `tick(t)` with `t < last_at` (a coarse clock, a test)
   must mean "not yet", not "wrap to 2^64 ms of silence". `saturating_sub` makes that explicit in one place.
7. **`window = 0` is not special-cased.** Zero means "no required silence", so the next tick fires; calls still
   coalesce per tick rather than one emission per call, which is the difference between a debouncer with a zero
   window and no debouncer at all.

## Complexity

| operation | time | space |
|---|---|---|
| `notify` | O(1) | O(1) |
| `tick` / `flush` | O(1) | O(1) (the batch is `Copy`) |
| `deadline` | O(1) | — |
| whole stream of n calls | O(n) | O(1) — memory does not grow with the burst |

The cheapest item in the tier, on purpose: a debouncer is three numbers and a comparison, and the interesting
content is the policy (window, edge, ceiling), not the data structure.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Firing on every call (throttle) | the consumer sees 37 writes instead of one | `a_burst_coalesces_into_one_batch` |
| Not resetting on each call | fires mid-burst, i.e. a throttle with extra steps | `every_call_restarts_the_window` |
| No `max_wait` | a sustained burst starves the consumer forever | `max_wait_prevents_starvation` |
| `max_wait < window` accepted | the ceiling fires before silence is possible: batches of one call | `max_wait_is_never_shorter_than_the_window` |
| Exclusive boundary (`> window`) | every emission is one tick late | `the_boundary_is_inclusive` |
| `now - last_at` unchecked | a backwards clock fires immediately (or panics in debug) | `a_backwards_clock_does_not_fire_early` |
| `deadline()` ignoring `max_wait` | the event loop oversleeps the forced emission | `deadline` assertions in two tests |
| Dropping calls while coalescing | the consumer sees "1" and the user's typing is lost | `folded + pending == 20` |
| A `Vec` of call timestamps | memory grows with the burst for no added information | the design: `pending: u32` |

## Follow-ups

- **Per-key debouncing** (`HashMap<K, Debouncer>`), which is what a per-field form needs — and the map's growth is
  the new problem: entries must expire or it leaks one debouncer per key ever seen.
- **Leading + trailing** (`leading: true`) for the "act now, then also settle" pattern, which needs a flag per
  batch and makes `notify`'s return value the interesting part.
- **Async version**: `wait_for_quiet().await` on top of 053's executor, where the debouncer becomes a `Future`
  that a timer wakes — the same policy with a completely different ownership story.

## Drills

**X05 · Timeouts, deadlines and cancellation.** Exercise: replace `with_max_wait`'s "minimum of two deadlines"
with a `tick` that only checks the ceiling, and find the test that fails (the batch then fires at `max_wait` even
when silence came first, so `a_single_call_fires_after_the_window` breaks once `max_wait > window`). Then set
`window = 100` and drive `notify`/`tick` from a real `Instant` loop with `sleep(10)`, and watch
`every_call_restarts_the_window` become timing-dependent: that is the argument for passing `now` in.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The C++ counterpart of this
number is a `std::chrono` + `condition_variable` debouncer that sleeps; this version is the pulled-clock shape,
which is what makes it testable and what item 035 already established for timers. Written for this item: the
`Batch` metadata, the `max_wait` ceiling measured from the first call, the `deadline()` minimum, and the eleven
tests.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
