# 007 — k-way merge of sorted streams

**Level:** 3/5 (intermediate) · **Time:** 35 min · **Topics:** `heaps`, `merging`

## Problem

Merge many already-sorted streams into one sorted stream with a heap of per-stream cursors, handling empty and ragged inputs.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/007 --- merge_k_sorted"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
