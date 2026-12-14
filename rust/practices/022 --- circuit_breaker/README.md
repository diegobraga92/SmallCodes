# 022 — Circuit breaker

**Time:** 40 min · **Topics:** state machines, resilience patterns, deterministic time

## Problem

Implement `CircuitBreaker` in `src/lib.rs`:

- States: `Closed`, `Open`, `HalfOpen`.
- `new(threshold, reset_ms)` starts closed.
- `allow(now)` permits calls while closed. An open breaker rejects calls until
  `now - opened_at >= reset_ms`, then transitions to `HalfOpen` and permits a
  probe.
- `on_failure(now)` counts failures; reaching `threshold` opens the breaker and
  records `opened_at`. A failure while half-open reopens it and starts a new
  window.
- `on_success()` clears the failure count and closes the breaker.

All time arrives as an argument, so no timers are needed.

## Follow-ups

- How would you allow only one in-flight probe in `HalfOpen`?
- Should a slow call count as a failure? How would you add a timeout dimension?
- What observability signals would you expose for state transitions?

## Run

```sh
cd "rust/practices/022 --- circuit_breaker"
cargo test --offline
```

## Reference

The reference implementation and its tests live in `solution/`; attempt the exercise before looking at them.
