# 023 — Streaming median

## Problem

Insert numbers one at a time and report the median after every insert. Re-sorting on each
step is O(n log n) per insert; the two-heap trick makes insert O(log n) and the query O(1),
which is the answer the question is looking for.

## Interface

```rust
MedianFinder::new()
.insert(&mut self, value: i32)
.median(&self) -> Option<f64>      // None on an empty stream
.len() / .is_empty()
```

## Why this design

1. **Two heaps with a size invariant.** `lower` is a max-heap holding the smaller half, `upper`
   a min-heap (`BinaryHeap<Reverse<_>>`) holding the larger half, with sizes equal or `lower`
   one ahead. The median is then either `lower.peek()` or the average of the two tops — no
   scanning, no sorting.
2. **Push-then-rebalance, not compare-then-branch.** Every value goes into `lower`, its maximum
   moves to `upper`, and one comes back if `upper` overtook. One path through the code instead
   of four cases, and O(log n) either way — a deliberate readability trade, not a claim that
   the algorithm is faster.
3. **`Option<f64>` from `median`, not `NaN` or a panic.** An empty stream has no median. The
   original `unwrap()`ed both heaps, so the first query on an empty finder panicked; `NaN`
   would be worse, because it propagates silently through every downstream average.

## Complexity

| | |
|---|---|
| `insert` | O(log n) — up to two heap operations |
| `median` | O(1) — two `peek`s |
| space | O(n) across both heaps |

## What breaks

- **Averaging unconditionally.** The first version returned `(lower.peek() + upper.peek()) / 2`
  whenever both were non-empty, so `[1, 2, 3]` reported 2.5. The halves must be averaged only
  when their sizes are *equal*; the oracle test caught this on its first run.
- **`i32` addition before conversion.** `(a + b) as f64 / 2.0` overflows when both middles are
  near `i32::MAX`. Converting each side first removes it, and the test uses `i32::MAX` and
  `i32::MIN` together (median `-0.5`).
- **Duplicates.** `[2, 2, 2]` has median 2 — the heaps count values rather than storing a set,
  so nothing is collapsed.
- **An empty stream.** `None`, not `0.0`.
- **Precision above 2⁵³.** The result is `f64`; integers past 2⁵³ lose units. For exact
  rational medians, return the two middles (`Option<(i32, i32)>`) and let the caller decide.
- **Removal.** There is no delete: the design is append-only, and removing from a heap is
  O(n). A sliding-window median needs a different structure (two balanced multisets with
  deletion, e.g. `BTreeMap` counts).

## Follow-ups

1. **Sliding-window median** — the same two halves plus deletions, or a `BTreeMap<value, count>`
   with rank queries; the interview follow-up that follows this one.
2. **Generic over `Ord`** (`MedianFinder<T: Ord>`) with an `f64` specialisation, since floats
   are not `Ord` and need a documented NaN policy.
3. **Exact integer result** (`Option<(i32, i32)>`) so downstream code can avoid floating point
   entirely.
4. **Percentiles** — the same structure generalises to any quantile with two heaps kept at a
   ratio, which is what latency monitoring actually needs.

## Drills

[`D01`](../../README.md#d01--unsafe-free-o1-lru) (data-structure and complexity
tradeoffs) in [§5](../../README.md#5-theory-drills).

## Provenance

The original was a `main` with three hand-written sequences and no tests; `median()` panicked on
an empty finder and averaged unconditionally, which is invisible for the sequences it happened
to print. It is now `Option`-returning, keeps the averages only in the even case, and has seven
tests including an oracle that compares against a sorted copy after each of 200 inserts.
