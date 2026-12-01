# 029 — Thread-safe counter

## Problem

A counter that many threads increment. The API is one line; the interview is about *why* an
atomic replaces a mutex, and whether `Ordering::Relaxed` is a bug or a decision.

## Interface

```rust
Counter::new()                 // Default too
.inc(&self)                    // +1
.inc_by(&self, delta: usize)
.get(&self) -> usize           // snapshot
```

## Why this design

1. **`AtomicUsize`, not `Mutex<usize>`.** An increment is a single `lock xadd`; the mutex costs
   an acquire/release pair, a possible park/unpark, and a critical section that serialises the
   threads even when they only want to add one. The mutex wins when the protected value is a
   *structure* (several fields that must move together) — not for one integer.
2. **`Relaxed` is correct here, and the comment says why.** Relaxed still guarantees a single
   total modification order per atomic, so no increment is lost. What it gives up is ordering
   *between* this counter and other memory — which is exactly what you need if the count is used
   as a "the payload is ready" flag, and exactly what you do not need if it is only ever
   counted. Writing `SeqCst` "to be safe" hides that reasoning rather than showing it.
3. **`&self`, not `&mut self`, and no `Mutex` in the public API.** Sharing works through `&`:
   `thread::scope` needs no `Arc` at all, and `Arc<Counter>` is only for when the counter must
   outlive its threads. That is the ownership decision the item is testing.

## Complexity

| | |
|---|---|
| `inc`, `get` | O(1) — one atomic operation |
| space | O(1), one cache line |

The real cost is contention, not complexity: every core that increments must take exclusive
ownership of the same cache line, so throughput plateaus and can even fall as threads are added.

## What breaks

- **`+=` on a plain field.** `self.count += 1` through a shared reference does not compile,
  which is the borrow checker doing you a favour; the equivalent bug in C++/Java loses updates.
- **`Relaxed` used as a publication flag.** If the counter signalled "data written", readers
  could observe the count without the data. `Release`/`Acquire` is the fix, and the type system
  will not tell you.
- **Snapshot semantics.** `get()` is not a barrier: between the load and the caller's next
  instruction, another thread may increment. Code that needs "all increments before this point
  are visible" needs stronger ordering and a different API.
- **Counter width.** `usize` wraps at `2^64` on 64-bit (practically never) and at `2^32` on
  32-bit; `AtomicU64` would be portable but unnecessary for a demo.
- **Contention.** Ten threads incrementing one atomic can be *slower* than one thread, because
  the cache line ping-pongs between cores. Sharding is the standard answer.

## Follow-ups

1. **Sharded counter** — `[CachePadded<AtomicUsize>; N]`, one per thread or per core, summed on
   read. The classic next question, and it is why `crossbeam-utils::CachePadded` exists.
2. **`fetch_update` / `compare_exchange`** to add a "reset to zero and return the previous
   value" operation atomically, which is what metrics export needs.
3. **Thread-local accumulation** with periodic flush: cheapest under extreme contention, at the
   cost of stale reads.
4. **A benchmark** (`criterion`) comparing `Relaxed`, `SeqCst`, mutex and sharded variants — the
   numbers make the argument that the prose cannot.

## Drills

[`S08`](../../README.md#s08--arcmutex-vs-arcatomic-vs-rwlock-measured) and
[`X03`](../../README.md#x03--contention-migration-with-measurements) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original was a correct 66-line `main` — atomics, `Arc`, ten threads — with no tests and an
`Ordering::Relaxed` that nothing explained. It now has `Default`, `inc_by`, docs that state when
`Relaxed` stops being sufficient, and five tests including ten-thread no-lost-update and a
scope-based borrow that needs no `Arc`.
