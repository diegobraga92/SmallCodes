# 008 — Thread pool with result propagation

**Level:** 3/5 (intermediate) · **Time:** 60 min · **Topics:** `concurrency`, `synchronisation`

## Problem

A fixed set of workers pulling jobs from a queue: submit returns a future, a throwing task delivers its exception to that future, and stop drains then joins.

## Interface

Declarations live in `thread_pool.hpp` under `namespace ladder`; `tests.cpp` is the
contract. The reference implementation, demo and build live in `solution/`.

## Exercise

Implement `thread_pool.cpp` (and add your own checks if useful). Attempt the task
before opening `solution/`.

## Run

```sh
cd "cpp/practices/008 --- thread_pool"
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
# reference:
cd solution && cmake -S . -B build && cmake --build build -j && ctest --test-dir build --output-on-failure
```
