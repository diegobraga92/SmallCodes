# 012 — Bounded blocking queue

**Level:** 3/5 (intermediate) · **Time:** 45 min · **Topics:** `threads`, `condvar`, `mutex`

## Problem

A bounded MPMC queue using a `Mutex` and two `Condvar`s, with blocking `push`/`pop` and `close` that wakes every waiter.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/012 --- blocking_queue"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
