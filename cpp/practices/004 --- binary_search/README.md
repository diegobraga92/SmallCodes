# 004 — Generic iterator-based binary search

**Level:** 2/5 (core) · **Time:** 45 min · **Topics:** `algorithms`, `iterators`

## Problem

Write lower_bound from scratch, generic over iterator and comparison, then answer whether a value is present without the classic off-by-one.

## Interface

Declarations live in `binary_search.hpp` under `namespace ladder`; `tests.cpp` is the
contract. The reference implementation, demo and build live in `solution/`.

## Exercise

Implement `binary_search.cpp` (and add your own checks if useful). Attempt the task
before opening `solution/`.

## Run

```sh
cd "cpp/practices/004 --- binary_search"
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
# reference:
cd solution && cmake -S . -B build && cmake --build build -j && ctest --test-dir build --output-on-failure
```
