# 044 · Circuit breaker (closed / open / half-open)

A three-state machine in front of a dependency: count consecutive failures while closed, refuse everything while
open, and let exactly one probe through when the window elapses. Time is an argument, so the whole thing is testable
without sleeping.

## Problem

- `CircuitBreaker::new(failure_threshold, open_for)`; `call(now, operation)` runs the operation or refuses it.
- `state(now)` → `Closed` / `Open` / `HalfOpen`, computed from `opened_at` and `now` (no mutation).
- `CallError::Rejected` (the operation never ran) vs `CallError::Inner(e)` (it ran and failed).
- A failed probe re-opens the breaker **and restarts the window**; a successful probe closes it.
- Stats: attempts, failures, rejections, openings, recoveries.

## Interface

```rust
pub type Millis = u64;

pub enum State { Closed, Open, HalfOpen }
pub enum CallError<E> { Rejected, Inner(E) }
impl<E> CallError<E> { pub fn is_rejected(&self) -> bool; pub fn into_inner(self) -> Option<E>; }

pub struct Stats { pub attempts: u64, pub failures: u64, pub rejected: u64,
                   pub openings: u64, pub recoveries: u64 }

impl CircuitBreaker {
    pub fn new(failure_threshold: u32, open_for: Millis) -> Self;
    pub fn state(&self, now: Millis) -> State;
    pub fn call<T, E>(&mut self, now: Millis, operation: impl FnOnce() -> Result<T, E>)
        -> Result<T, CallError<E>>;
    pub fn stats(&self) -> Stats;
}
```

## Why this design

1. **Fail fast is a feature for the *caller*, not for the dependency.** Once a dependency is down, retrying (042) and
   waiting for timeouts turns a 20 ms error into a 5 s error, and ties up every thread in the caller. The breaker
   converts that into a microsecond rejection, which is the only way a caller can fail gracefully.
2. **Consecutive failures, not a rate.** A rate needs a window, a window needs samples, and "10% over 30 s" is
   meaningless at 3 req/min. One counter answers the question that matters for a request-scoped dependency, and the
   limitation is stated: a dependency failing 50% of the time in a regular pattern never trips this breaker.
3. **Half-open with a single probe.** The dangerous moment is the transition back: opening the floodgates "to see if
   it is back" re-creates the outage. One probe answers the question; its result decides, and a failed probe restarts
   the window so a permanently sick dependency is probed once per `open_for`, not continuously.
4. **`state()` is pure.** Computing the state from `(state, opened_at, now)` means a health endpoint can *report*
   `HalfOpen` without *causing* it. If inspection mutated the breaker, a `/healthz` poll every second would keep a
   flapping dependency closed.
5. **The effective state is captured once per call.** `call` reads `state(now)` into a local and uses it for both the
   admission decision and the outcome handling. Reading `self.state` (the stored field) instead is exactly the bug
   the tests caught in this item: the probe was admitted, but the success branch compared against `Open` and never
   closed the breaker, so it stayed half-open forever.
6. **Rejection is a distinct error variant.** `is_rejected()` is what a retry loop must check: retrying a rejection
   is how a breaker gets hammered from the inside. Wrapping the inner error in the same type as the rejection would
   lose that distinction at the type level.
7. **Saturating time arithmetic.** `now.saturating_sub(opened_at)` means a clock that goes backwards reads as "zero
   elapsed" (still open) instead of a wrapped `u64` that looks like an eternity of elapsed time.

## Complexity

| operation | time | space |
|---|---|---|
| `state` | O(1) | O(1) |
| `call` | O(1) + the operation | O(1) |
| whole lifetime | — | O(1): four counters and five fields |

A breaker is deliberately tiny: it is on the hot path of every outbound request, and anything with a lock or an
allocation there becomes the bottleneck it was meant to protect against.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| No breaker at all | every caller waits for a timeout while the dependency is down | the design |
| Opening on the first failure | a single blip takes the dependency out of service | `the_breaker_opens_at_the_threshold_and_not_before` |
| Never resetting the count on success | intermittent failures accumulate forever and open the breaker | `a_success_resets_the_consecutive_count` |
| Letting all traffic through when half-open | the recovery wave is the second outage | `a_successful_probe_closes_the_breaker` (one probe) |
| Failed probe leaving the window alone | a probe every request, i.e. no protection at all | `a_failed_probe_reopens_and_restarts_the_window` |
| Reading the stored state instead of the effective one | the probe is admitted but the breaker never closes | the `effective` local in `call` |
| Mutating the state in `state()` | polling a health endpoint keeps a sick dependency closed | `state` takes `&self` |
| Swallowing the rejection into the inner error | callers retry rejections and hammer their own breaker | `a_rejection_is_distinguishable_from_an_inner_error` |
| `now - opened_at` unchecked | a rewound clock re-opens the window early or panics | `a_backwards_clock_does_not_open_the_window` |
| `failure_threshold = 0` accepted | the breaker is open before it ever sees a call | `a_zero_threshold_is_refused` |

## Follow-ups

- **Concurrency**: the current `call(&mut self)` serialises callers, and two threads could both be admitted as the
  probe in `HalfOpen`. The fix is a `Mutex`/atomics plus an `in_flight: bool` so exactly one probe survives —
  and then the interesting part is what a rejected probe does.
- **Rate-based and error-classified thresholds**: count only retryable errors (5xx, timeouts) and use a sliding
  window, so a 4xx storm does not open the breaker.
- **Composition with 042**: retry *outside* the breaker (`retry(breaker.call)`) means retries are rejected once it
  opens, which is the desired fail-fast; retry *inside* multiplies the load on a sick dependency by the retry count.

## Drills

**D05 · State machines and failure modes.** Exercise: write the state table on paper (3 states × 2 outcomes) and
check it against `call`; then delete the `self.state = effective;` line and find which test fails (the probe is
admitted but the next call is admitted again as a probe). Then add a `minimum_requests` gate so the breaker cannot
open during a cold start.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The three-state machine is the
standard one (Nygard's *Release It!*); this version adds the pure `state()` query, the effective-state capture, and
the saturating clock handling that make it testable. Written for this item: `CallError`, the `Stats` counters, the
probe semantics, and the ten tests.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
