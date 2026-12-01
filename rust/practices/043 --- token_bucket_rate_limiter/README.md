# 043 — Token-bucket rate limiter

## Problem

Allow up to `capacity` requests in a burst and then `rate` per second, forever. The bucket is the
easy part; the interview questions are the refill boundary, the retry hint, and how you test any
of it without `sleep`.

## Interface

```rust
RateLimiter::new(capacity: u32, refill_per_sec: f64)
RateLimiter::new_at(now: Instant, capacity, refill_per_sec)   // deterministic construction
.allow(&mut self) -> bool
.allow_at(&mut self, now: Instant) -> bool
.retry_after(&self) -> Option<Duration>
.retry_after_at(&self, now: Instant) -> Option<Duration>
.tokens_at(&self, now: Instant) -> f64
```

## Why this design

1. **Time as an argument, including in the constructor.** `allow_at` / `retry_after_at` /
   `new_at` take an `Instant`; the convenience methods pass `Instant::now()`. The original proved
   its refill with `sleep(1s)`, `sleep(2s)` and `sleep(500ms)` — three seconds per run, and flaky
   on a loaded machine. Now every boundary (`999 ms` versus `1 s`) is exact, in microseconds.
   `new_at` matters too: a limiter that starts its clock inside `new` makes "1 second after t₀"
   unreachable, because `t₀` was captured a few microseconds earlier.
2. **Float tokens, capped at capacity.** Token buckets are naturally fractional — 2 tokens/s
   means one token every 500 ms — so an integer bucket forces rounding and drifts. The cap is
   checked on every refill, and `capacity_caps_the_bucket` asserts that ten seconds at 10/s does
   not buy 100 requests after an idle period.
3. **`retry_after` returns `Option<Duration>`.** `Some(ZERO)` when the request would succeed now,
   `Some(d)` when a token will appear in `d`, `None` when the bucket can never refill (`rate == 0`)
   — the honest answer for a `Retry-After` header, instead of a huge invented duration.
4. **`saturating_duration_since`, and a monotonic `last_refill`.** A replayed or skewed timestamp
   must not panic (debug) or mint tokens (release): the elapsed time clamps to zero, and
   `last_refill` only ever moves forward.

## Complexity

| | |
|---|---|
| `allow_at`, `retry_after_at`, `tokens_at` | O(1) — a subtraction, a multiply, a min |
| space | O(1), four fields |

No timers, no background task, no allocations: the bucket is lazy, and the cost is paid at call
time by whoever asks.

## What breaks

- **Wall-clock versus monotonic time.** `Instant` is monotonic, so NTP steps cannot break the
  bucket — but it also cannot be serialised, so a distributed limiter needs a shared counter
  (Redis) rather than a local bucket.
- **A zero rate.** Legal (`allow` for the initial burst, never again) and `retry_after` says
  `None`. Rejecting it would forbid "no refill" configurations that are useful in tests.
- **Boundary arithmetic.** At exactly 500 ms a 2/s bucket must allow: the comparison is
  `tokens >= 1.0` after adding the full interval, and floating point makes "exactly" fragile —
  hence the millisecond tolerance in the assertions, and `f64` rather than integer tokens.
- **Fractional drift.** Every refill recomputes from `last_refill` instead of accumulating
  per-call, so many small steps equal one big step (asserted).
- **Per-key limiters.** One bucket is one subject; per-user limiting needs a map of buckets plus
  eviction, which is exactly why `021` and `057` exist.
- **No concurrency.** `&mut self` means the bucket is single-owner; sharing needs a mutex, which
  serialises every request behind one lock — the reason real limiters shard by key.

## Follow-ups

1. **`try_acquire(n)`** for weighted requests (a batch endpoint costs five tokens), with
   `retry_after` computed for the deficit.
2. **A keyed limiter** (`HashMap<String, Bucket>` plus idle eviction) — the `057` shape — and a
   comparison against the sliding-window limiter in `057/src/ring.rs`.
3. **A `Clock` trait** so `new()` does not read the global clock at all, which is the next step
   past `new_at` when the API must not take `Instant` from every caller.
4. **Expose Prometheus counters** (allowed, refused, tokens available) — the observability half
   of a limiter, and the thing that tells you the capacity is wrong.

## Drills

[`S08`](../../README.md#s08--arcmutex-vs-arcatomic-vs-rwlock-measured) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original was 123 lines with four `assert` blocks inside `main` and three `sleep` calls (3.5
seconds per run). It now has `new_at`, `allow_at`, `retry_after_at` and `tokens_at`, a guard
against backwards timestamps, and nine tests that cover the burst, the exact refill boundary, the
capacity cap, fractional refill, accumulation across steps, retry arithmetic, a zero rate, and
non-consuming introspection — all in under a millisecond.
