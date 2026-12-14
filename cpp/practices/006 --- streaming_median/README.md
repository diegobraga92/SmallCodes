# 006 — Streaming median with two heaps

**Level:** 3/5 (intermediate) · **Time:** 60 min · **Topics:** `containers`, `heaps`

## Problem

Insert numbers one at a time and report the median after every insert: two heaps make insert O(log n) and the query O(1).

## Interface

Declarations live in `streaming_median.hpp` under `namespace ladder`; `tests.cpp` is the
contract. The reference implementation, demo and build live in `solution/`.

## Exercise

Implement `streaming_median.cpp` (and add your own checks if useful). Attempt the task
before opening `solution/`.

## Run

```sh
cd "cpp/practices/006 --- streaming_median"
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
# reference:
cd solution && cmake -S . -B build && cmake --build build -j && ctest --test-dir build --output-on-failure
```
