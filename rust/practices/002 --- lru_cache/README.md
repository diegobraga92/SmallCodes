# 002 — LRU cache

**Level:** 3/5 (intermediate) · **Time:** 40 min · **Topics:** `data-structures`, `lru`, `caching`

## Problem

An LRU cache that tracks recency with a monotonic tick indexed by a `BTreeMap` for O(log n) eviction of the least-recently used entry.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/002 --- lru_cache"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
