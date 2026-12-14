# 004 — Streaming median with two heaps

**Level:** 3/5 (intermediate) · **Time:** 35 min · **Topics:** `heaps`, `streaming`

## Problem

Maintain a running median in O(log n) per element with a max-heap and a min-heap kept within one of each other, checked against brute force.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/004 --- streaming_median"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
