# 012 — Spinlock and guarded counter

**Time:** 40 min · **Topics:** atomics, memory ordering, RAII lock guard

## Problem

Implement `ladder::SpinLock` with `std::atomic_flag`, an RAII `LockGuard`, and a
`Counter` whose plain `long` is protected by the spinlock.

- `lock()` spins with `test_and_set` using acquire ordering; while spinning it
  polls with `test` (relaxed) plus `yield` to avoid hammering the cache line.
- `unlock()` clears with release ordering.
- `LockGuard` acquires in the constructor and always releases in the destructor.
- Four threads incrementing 50,000 times each must produce exactly 200,000.

## Follow-ups

- What memory order is required for `unlock()` and why is `relaxed` wrong?
- When is a spinlock worse than `std::mutex`? (Hint: oversubscription,
  preemption, long critical sections.)
- How does a test-and-test-and-set lock reduce cache-line traffic?

## Deliverable

Implement the types in `main.cpp`; the complete self-checking reference is in `solution/main.cpp`, then:

```sh
cd "cpp/practices/012 --- spinlock_and_counter"
cmake -S . -B build && cmake --build build -j
# reference implementation and checks:
cd solution && cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/spinlock_and_counter
```

## Reference

The root is the starter (`main.cpp`); the complete self-checking reference lives
in `solution/`. Attempt the drill before opening it.
