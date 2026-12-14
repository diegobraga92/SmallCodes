# 023 — Data parallelism with scoped threads

**Level:** 4/5 (advanced) · **Time:** 45 min · **Topics:** `threads`, `parallelism`

## Problem

Map over a slice with `thread::scope` and chunked worker threads, preserving order with no `'static` bounds and no external crate.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/023 --- parallel_map"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
