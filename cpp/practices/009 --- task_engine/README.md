# 009 — Capstone: a task engine

**Level:** 5/5 (expert) · **Time:** 60 min · **Topics:** `capstone`, `containers`, `threads`, `algorithms`

## Problem

Integrate the ladder: a task engine runs std::function jobs in priority order, or concurrently across threads with a result map that is identical regardless of completion order.

## Interface

Declarations live in `task_engine.hpp` under `namespace ladder`; `tests.cpp` is the
contract. The reference implementation, demo and build live in `solution/`.

## Exercise

Implement `task_engine.cpp` (and add your own checks if useful). Attempt the task
before opening `solution/`.

## Run

```sh
cd "cpp/practices/009 --- task_engine"
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
# reference:
cd solution && cmake -S . -B build && cmake --build build -j && ctest --test-dir build --output-on-failure
```
