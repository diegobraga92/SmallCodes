# 013 — Thread pool with graceful shutdown

**Level:** 3/5 (intermediate) · **Time:** 45 min · **Topics:** `threads`, `channels`, `raii`

## Problem

A fixed-size pool that runs boxed closure jobs and, on `Drop`, closes the channel and joins every worker so no job is abandoned.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/013 --- thread_pool"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
