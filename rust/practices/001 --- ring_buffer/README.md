# 001 — Fixed-capacity ring buffer

**Level:** 2/5 (core) · **Time:** 30 min · **Topics:** `data-structures`, `ring-buffer`

## Problem

A fixed-capacity buffer that overwrites the oldest value once full and iterates oldest-to-newest, accounting for wrap-around.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/001 --- ring_buffer"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
