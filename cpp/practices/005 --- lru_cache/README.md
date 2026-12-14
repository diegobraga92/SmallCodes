# 005 — LRU cache with O(1) get and put

**Level:** 3/5 (intermediate) · **Time:** 60 min · **Topics:** `containers`, `algorithms`

## Problem

Hold at most capacity entries, evicting the least recently used, with get and put both O(1) via a usage list and a hash map kept in agreement.

## Interface

Declarations live in `lru_cache.hpp` under `namespace ladder`; `tests.cpp` is the
contract. The reference implementation, demo and build live in `solution/`.

## Exercise

Implement `lru_cache.cpp` (and add your own checks if useful). Attempt the task
before opening `solution/`.

## Run

```sh
cd "cpp/practices/005 --- lru_cache"
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
# reference:
cd solution && cmake -S . -B build && cmake --build build -j && ctest --test-dir build --output-on-failure
```
