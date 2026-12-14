# 021 — Retry with exponential backoff

**Time:** 35 min · **Topics:** generics, closures, error handling, policy design

## Problem

Implement a deterministic retry helper in `src/lib.rs`:

- `RetryPolicy { max_attempts, base_ms, cap_ms }`: `delay(attempt)` returns
  `base_ms << (attempt - 1)` clamped to `cap_ms` for a 1-based attempt, without
  overflowing shifts.
- `run_retry(policy, op)` calls `op(1)`, `op(2)`, ... until it returns `Ok` or
  `max_attempts` is reached.
- `RetryOutcome` carries the final `result`, the number of `attempts`, and the
  `delays` that would have been slept between failed attempts (the last failure
  does not schedule a delay).
- No actual sleeping or blocking; callers decide how to wait.

## Follow-ups

- How would you add full jitter (`rand::random::<u64>() % delay`) and why is
  jitter important when many clients retry together?
- Which errors should be retried and which should fail fast?
- How would you enforce a total deadline across all attempts?

## Run

```sh
cd "rust/practices/021 --- retry_backoff"
cargo test --offline
```

## Reference

The reference implementation and its tests live in `solution/`; attempt the exercise before looking at them.
