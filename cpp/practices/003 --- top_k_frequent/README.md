# 003 — Top-K frequent tokens

**Level:** 2/5 (core) · **Time:** 45 min · **Topics:** `containers`, `algorithms`

## Problem

Count tokens as they arrive and answer the K most frequent on demand, ordered by count then token so the result is deterministic.

## Interface

Declarations live in `top_k_frequent.hpp` under `namespace ladder`; `tests.cpp` is the
contract. The reference implementation, demo and build live in `solution/`.

## Exercise

Implement `top_k_frequent.cpp` (and add your own checks if useful). Attempt the task
before opening `solution/`.

## Run

```sh
cd "cpp/practices/003 --- top_k_frequent"
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
# reference:
cd solution && cmake -S . -B build && cmake --build build -j && ctest --test-dir build --output-on-failure
```
