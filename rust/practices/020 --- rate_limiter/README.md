# 020 — Token-bucket rate limiter

**Time:** 35 min · **Topics:** time-based accounting, floats, deterministic tests

## Problem

Implement `TokenBucket` in `src/lib.rs`:

- `TokenBucket::new(capacity, refill_per_sec, now_ms)` starts with a full bucket.
- `try_acquire(now_ms, n)` refills from elapsed time first, then subtracts `n`
  only if enough tokens exist; the bucket never goes below zero.
- `available(now_ms)` refills and returns the current token count.
- Refill is `elapsed_seconds * refill_per_sec`, capped at `capacity`. Timestamps
  that move backwards must not mint tokens.

No dependencies and no sleeping: time is always passed in explicitly.

## Follow-ups

- What is the difference between this and a fixed-window counter under bursts?
- How would you key one bucket per client and evict idle buckets?
- Why is an injected timestamp easier to test and compose than `Instant::now()`?

## Run

```sh
cd "rust/practices/020 --- rate_limiter"
cargo test --offline
```

## Reference

The reference implementation and its tests live in `solution/`; attempt the exercise before looking at them.
