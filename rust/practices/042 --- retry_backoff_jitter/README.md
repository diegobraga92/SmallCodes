# 042 · Retry with backoff and jitter

Exponential backoff is the easy half. The half that decides whether a recovering service survives the retry wave is
**jitter**, and the half that makes the whole thing reviewable is that the clock and the randomness are parameters.

## Problem

- `RetryPolicy { max_attempts, base, cap, jitter }`; `delay(attempt, entropy)` gives the wait before an attempt.
- Four jitter strategies: `None`, `Full`, `Equal`, `Decorrelated`.
- `retry(policy, operation, on_delay, entropy)` runs the operation, calls `on_delay` between attempts, and returns
  `Outcome { result, attempts, total_delay }`.
- Delays saturate; the cap bounds the tail; `max_attempts` counts executions and cannot be zero.

## Interface

```rust
pub type Millis = u64;

pub enum Jitter { None, Full, Equal, Decorrelated }

pub struct RetryPolicy { pub max_attempts: u32, pub base: Millis, pub cap: Millis, pub jitter: Jitter }

impl RetryPolicy {
    pub fn new(max_attempts: u32, base: Millis, cap: Millis, jitter: Jitter) -> Self;
    pub fn raw_delay(&self, attempt: u32) -> Millis;          // base × 2^(n-1), capped
    pub fn delay(&self, attempt: u32, entropy: u64) -> Millis; // + jitter
}

pub struct Outcome<T, E> { pub result: Result<T, E>, pub attempts: u32, pub total_delay: Millis }

pub fn retry<T, E, F, S, R>(policy: &RetryPolicy, operation: F, on_delay: S, entropy: R) -> Outcome<T, E>
where F: FnMut(u32) -> Result<T, E>, S: FnMut(Millis), R: FnMut() -> u64;
```

## Why this design

1. **Jitter is not decoration.** A thousand clients that failed in the same millisecond and sleep
   `100 / 200 / 400 ms` wake together and re-attack together. `full_jitter_decorrelates_clients` measures it: with
   no jitter the thousand clients produce **one** distinct wake-up time; with full jitter they produce more than 700.
   That is the whole argument, and it fits in one assertion.
2. **Four strategies because the trade is real.** `None` is the baseline. `Full` (`[0, raw]`) spreads best but can
   retry immediately, which for a rate-limited API burns quota. `Equal` (`[raw/2, raw]`) keeps at least half the
   backoff and still spreads. `Decorrelated` (`[base, raw × 3]`, capped) is AWS's recommendation: it also escapes
   the plateau where every client is capped at the same maximum. Picking one is a decision the caller makes
   explicitly, not a default buried in a library.
3. **The cap is the part that actually bounds the damage.** `base = 100 ms` doubling reaches 26 minutes at attempt
   15; nothing good happens after the first minute, and a caller that waited 26 minutes will time out first. `cap`
   makes the tail predictable, and `the_cap_bounds_every_delay` pins `[0, 100, 200, 250, 250, 250]` exactly.
4. **Both the clock and the entropy are arguments.** `retry` never sleeps and never calls an RNG: the caller passes
   `thread::sleep` and `rand::random()` in production, and a test passes a `Vec` recorder and `|| 0`. That is why
   the eleven tests here run in a millisecond and assert exact sequences — a retry test that sleeps is a test that
   gets skipped.
5. **`max_attempts` is attempts, and zero panics at construction.** "Retry 3 times" is ambiguous (3 or 4 calls?), so
   the field is named for executions. Zero attempts would mean "never call the operation", a configuration bug that
   must be loud rather than a policy that silently returns a synthetic error.
6. **`Outcome` carries the numbers.** `attempts` and `total_delay` are what a log line or a metric needs: "gave up
   after 3 attempts and 700 ms" is debuggable, a bare `Err` is not. The type also makes the retry loop's contract
   testable without inspecting side effects.
7. **Integer arithmetic with explicit saturation.** `base.saturating_mul(1 << shift).min(cap)` cannot overflow at
   `attempt = 63`, and `delay` clamps the jittered result to `cap` so a decorrelated delay cannot exceed the policy.

## Complexity

| operation | time | space |
|---|---|---|
| `raw_delay` / `delay` | O(1) | O(1) |
| `retry` with `a` attempts | O(a × operation + Σ delays), wall clock | O(1) |
| whole run | bounded by `max_attempts × cap` in the worst case | — |

Worst-case wall clock is the number to put in a timeout budget: `max_attempts = 3`, `cap = 1 s` means a caller can
block for ~3 s, so its own timeout must be larger or the retry is pointless.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| No jitter | every client retries on the same tick: a self-inflicted DDoS on recovery | `full_jitter_decorrelates_clients` |
| No cap | attempt 15 sleeps 26 minutes; the caller timed out long ago | `the_cap_bounds_every_delay` |
| Jitter applied as `raw ± noise` | negative delays, or delays under the base with `Equal` | `equal_jitter_keeps_at_least_half` |
| `max_attempts` read as "retries" | one more request than the policy says, against a failing dependency | `retry_stops_at_max_attempts_and_keeps_the_last_error` |
| Sleeping inside the library | untestable, and one `sleep` in a `#[test]` slows the whole suite | the design: `on_delay` |
| Calling the RNG inside the policy | delays cannot be asserted; the test becomes a distribution check | the design: `entropy` argument |
| Retrying non-idempotent operations | a double charge / double insert on a timeout | the README of 047: only idempotent calls get retried |
| Overflow in `base × 2^n` | a wrapped delay of ~0, i.e. an immediate retry storm | `saturating_mul` + `.min(cap)` |

## Follow-ups

- **Retry budgets** (gRPC's approach): a shared token bucket per dependency, so retries cannot exceed 10% of traffic.
  Jitter spreads *when* the retries happen; a budget limits *how many* — and without one, retries are an amplifier.
- **Per-error classification**: retry only 5xx/`Timeout`/`Unavailable`, never 4xx. That turns `retry` into a
  predicate over `E` and is the natural pairing with 044's circuit breaker.
- **Hedging**: send a second request if the first is slow, cancel the loser. Different problem (tail latency, not
  failure), same timer machinery from 035.

## Drills

**W11 · Exponential backoff and jitter; S09 · fault injection.** Exercise: set `Jitter::None`, run
`full_jitter_decorrelates_clients`, and confirm it reports one distinct wake-up time. Then add a fifth strategy,
`Decorrelated` without the cap, and find the test that catches it (`decorrelated_jitter_can_exceed_the_raw_delay`
asserts the ceiling). Then wire `retry` to a mock HTTP client from 047 and only retry 503s.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The four strategies follow the
published AWS "Exponential Backoff and Jitter" analysis; the injected `on_delay`/`entropy` shape is this item's
adaptation for deterministic tests, and the same trick as items 022, 035 and 036. Written for this item: the
`Jitter` enum with explicit bands, the `Outcome` summary, and the eleven tests including the correlated-vs-spread
measurement.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
