# 018 — TTL cache with an injected clock

**Time:** 40 min · **Topics:** generics, expiry semantics, testability

## Problem

Implement `ladder::TtlCache<Key, Value>`:

- Construct with a TTL in milliseconds and a `std::function<int64_t()>` clock.
- `put(key, value)` stores the value with deadline `now + ttl`.
- `get(key)` returns `std::optional<Value>`; an expired entry is removed lazily
  and returns `std::nullopt`. The deadline is exclusive (`now == deadline` is
  expired).
- `sweep()` removes all expired entries and returns the count.
- `size()` reports stored entries (it may include expired ones until accessed or
  swept).

No threads are required; determinism comes from the injected clock.

## Follow-ups

- Why is an injected clock better than `std::chrono::steady_clock::now()` for
  tests?
- How would you add an LRU capacity bound on top of TTL?
- What race appears if multiple threads share the cache, and what lock granularity
  would you choose?

## Deliverable

Implement `TtlCache` in `main.cpp` (the complete self-checking reference is in `solution/main.cpp`), then:

```sh
cd "cpp/practices/018 --- ttl_cache"
cmake -S . -B build && cmake --build build -j
# reference implementation and checks:
cd solution && cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/ttl_cache
```

## Reference

The root is the starter (`main.cpp`); the complete self-checking reference lives
in `solution/`. Attempt the drill before opening it.
