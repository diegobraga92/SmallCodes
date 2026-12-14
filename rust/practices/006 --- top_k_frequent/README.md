# 006 — Top-K frequent values with a min-heap

**Level:** 3/5 (intermediate) · **Time:** 35 min · **Topics:** `heaps`, `selection`

## Problem

Find the `k` most frequent values with a bounded min-heap, ordering ties deterministically without sorting everything.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/006 --- top_k_frequent"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
