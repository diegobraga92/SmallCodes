<!-- extended item: over the 60-minute main-ladder budget -->
# 001 — Lock-free SPSC queue

## Problem

- `SpscQueue::with_capacity(n)` — `n` a non-zero power of two; one producer thread, one consumer thread. - `push(value) -> Result<(), T>` returns the value back when full (the caller decides to block, retry or drop). - `pop() -> Option<T>`; `len()`, `is_empty()`, `capacity()`. - No allocation after construction, no locks, no spinning inside the queue. - `Send` when `T: Send`; `Drop` drops **exactly** the items held, never the whole buffer.

## Examples

`cargo test` runs the assertions.

## Interface

The public API and tests are in `src/lib.rs` (or `src/main.rs`).

## Run

```sh
cd "rust/practices/extended/001 --- lockfree_spsc_queue"
cargo test --offline
```
