# 030 — Bounded blocking queue

## Problem

A FIFO queue with a capacity: producers block when it is full, consumers block when it is empty.
The buffer is trivial (`VecDeque`); the item is the *coordination* — two condition variables, the
`while` loop around each wait, and what happens when a thread panics.

## Interface

```rust
BoundedQueue::new(capacity)          // panics on 0
.push(&self, item)                   // blocks while full
.pop(&self) -> T                     // blocks while empty
.try_push(&self, item) -> Result<(), T>
.try_pop(&self) -> Option<T>
.len() / .is_empty() / .capacity()
```

## Why this design

1. **Two `Condvar`s, not one.** Producers wait on `not_full`, consumers on `not_empty`, and each
   side notifies only the side that can now make progress. One shared condition variable works
   and wakes threads that cannot proceed, which shows up as thundering-herd wakeups under load.
2. **`while`, never `if`, around each wait.** `Condvar::wait` may return spuriously, and a second
   producer can take the freed slot between the notify and this thread re-acquiring the lock.
   Both are textbook traps and both are only correct with the loop.
3. **Notify *after* unlocking.** Notifying while holding the lock is correct but pointless: the
   woken thread immediately blocks on the mutex that is about to be released.
4. **Poison recovery with `PoisonError::into_inner`.** A panicking producer poisons the mutex,
   and `unwrap()` would then turn that into a permanent outage for every other thread. The
   queue's invariant is "a `VecDeque` of at most `capacity` items", and the only mutations are
   `push_back`/`pop_front`, so a poisoned lock cannot hide a half-updated buffer.
5. **`capacity == 0` panics at construction.** Accepting it means every push blocks forever on a
   queue that can never accept anything — a hang with no error message.

## Complexity

| | |
|---|---|
| `push`, `pop` | O(1) amortised, plus whatever the lock costs |
| `try_*`, `len` | O(1) |
| space | O(capacity) |

## What breaks

- **A lost wakeup.** Notify the wrong variable, or drop the `while`, and a producer can sleep
  while the queue has room — the classic bug that only appears under load.
- **A poisoned mutex, propagated.** `lock().unwrap()` in every method turns one panicking
  worker into a wedged process; the tests here cannot trigger it (it needs a `T` whose `Drop`
  panics inside the critical section), so the behaviour is documented rather than asserted.
- **No `close()`.** There is no way to tell blocked threads "no more items are coming", so a
  shutdown protocol has to poison them (drop the queue) or use timeouts. This is the item's
  biggest gap: `pop` should return `Result<T, Closed>`. Adding it changes every signature, which
  is why it is a follow-up rather than a half-done feature.
- **No timeout variants.** `pop` can block forever; a real queue needs `pop_timeout` for
  shutdown, and `recv_timeout`-style semantics are subtle (spurious timeouts).
- **Capacity is a hard bound, not a hint.** A slow consumer blocks every producer; there is no
  drop-oldest policy, which is what a metrics pipeline usually wants instead.
- **`T: Send` only at the call site.** The type itself allows non-`Send` items; sharing across
  threads requires the caller to respect `Send`, and `Sync` follows from the mutex.

## Follow-ups

1. **`close()` and `Result`-returning `push`/`pop`** — the change that makes this usable for
   shutdown, with tests for "blocked consumer is woken and gets `Closed`".
2. **Timeout variants** (`pop_timeout(Duration)`) built on `Condvar::wait_timeout`, plus the
   test for a timeout that races with a push.
3. **Drop-oldest capacity policy** for telemetry-shaped traffic: never block the producer, count
   what was dropped — then compare against the blocking version in a benchmark.
4. **A lock-free SPSC ring buffer** for the single-producer/single-consumer case, which is where
   the mutex disappears entirely (and where the atomics from `029` come back).

## Drills

[`S04`](../../README.md#s04--bounded-blocking-queue-with-condvar) and
[`X04`](../../README.md#x04--deadlock-and-poisoning-lab) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original was a 149-line `main`: correct code, five "tests" inside it, `sleep`-based
demonstrations and `lock().unwrap()` everywhere. It now uses poison-recovering locks, refuses a
zero capacity, gained `capacity`/`is_empty`, and has eight tests — including two that assert
blocking without asserting wall-clock time (a consumer that must still be parked, then an item
that unblocks it) and one where two producers and a consumer push 200 items through a queue of
capacity 3.
