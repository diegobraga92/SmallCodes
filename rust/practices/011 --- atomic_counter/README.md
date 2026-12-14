# 011 — Atomic counter shared across threads

**Level:** 3/5 (intermediate) · **Time:** 30 min · **Topics:** `threads`, `atomics`

## Problem

A lock-free counter built on `AtomicU64`, shared across threads via `Arc` and proven race-free under concurrent adds.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/011 --- atomic_counter"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
