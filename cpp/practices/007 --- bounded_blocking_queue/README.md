# 007 — Bounded blocking queue

**Level:** 3/5 (intermediate) · **Time:** 60 min · **Topics:** `concurrency`, `synchronisation`

## Problem

A FIFO with a capacity: producers block when full, consumers block when empty, and close wakes everyone so shutdown never hangs.

## Interface

Declarations live in `bounded_blocking_queue.hpp` under `namespace ladder`; `tests.cpp` is the
contract. The reference implementation, demo and build live in `solution/`.

## Exercise

Implement `bounded_blocking_queue.cpp` (and add your own checks if useful). Attempt the task
before opening `solution/`.

## Run

```sh
cd "cpp/practices/007 --- bounded_blocking_queue"
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
# reference:
cd solution && cmake -S . -B build && cmake --build build -j && ctest --test-dir build --output-on-failure
```
