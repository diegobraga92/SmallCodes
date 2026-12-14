# 015 — Min-heap timer scheduler

**Level:** 3/5 (intermediate) · **Time:** 40 min · **Topics:** `scheduling`, `heaps`

## Problem

A min-heap timer scheduler that fires due timers in order at an explicit clock and honours cancellation.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/015 --- timer_scheduler"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
