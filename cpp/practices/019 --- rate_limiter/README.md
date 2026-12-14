# 019 — Token-bucket rate limiter

**Time:** 35 min · **Topics:** time-based accounting, floating point, deterministic tests

## Problem

Implement `ladder::TokenBucket`:

- `TokenBucket(capacity, refill_per_sec, now_ms)` starts full.
- `try_acquire(now_ms, tokens = 1.0)` refills by elapsed time first, then takes
  tokens only if enough are available.
- `available(now_ms)` refills and returns the current token count.
- Refill is `elapsed_seconds * refill_per_sec`, capped at `capacity`; timestamps
  that go backwards must not add tokens.
- Works with fractional tokens for cost-based limits.

## Follow-ups

- How does this differ from a fixed-window counter under bursty traffic?
- How would you key buckets per user or API token and evict idle ones?
- Would you use `steady_clock` or wall-clock time in production, and why?

## Deliverable

Implement `TokenBucket` in `main.cpp` (the complete self-checking reference is in `solution/main.cpp`), then:

```sh
cd "cpp/practices/019 --- rate_limiter"
cmake -S . -B build && cmake --build build -j
# reference implementation and checks:
cd solution && cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/rate_limiter
```

## Reference

The root is the starter (`main.cpp`); the complete self-checking reference lives
in `solution/`. Attempt the drill before opening it.
