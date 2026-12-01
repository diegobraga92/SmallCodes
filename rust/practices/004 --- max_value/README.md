# 004 — Maximum of a slice

## Problem

Return the largest value in `&[i32]`. The question is entirely about the empty slice and
about what a "missing" answer looks like in the type system.

## Interface

```rust
max_of(xs: &[i32]) -> Option<i32>          // None when xs is empty
max_of_any<T: Ord>(xs: &[T]) -> Option<&T> // the same, without copying
```

## Why this design

1. **`Option`, not a sentinel.** Returning `0`, `i32::MIN` or `-1` for "empty" is the
   classic answer and it is wrong twice: the caller cannot distinguish "empty" from "the
   maximum really is that value", and `max_of(&[i32::MIN])` is a false negative. `Option`
   makes the case unmissable at the call site, which is where the decision belongs.
2. **`iter().max()`, not a hand-rolled loop.** Same O(n), same codegen in release, but the
   loop version needs an `arr[0]` that panics on empty and an `if empty` early return that
   duplicates the invariant. The standard library method is the idiomatic answer; writing the
   loop is only interesting when you explain *why* it is not better.
3. **A generic `&T` version beside the `i32` one.** `Ord` covers the types where "maximum" is
   total (`i32`, `&str`, `char`); the copy-free version is what a real caller with `String`s
   or structs wants. Floats deliberately do not appear: `f64` is only `PartialOrd`, so
   `max()` does not exist for them — the honest answer is `total_cmp` or `reduce` with a
   NaN policy, and that is a different item.

## Complexity

| | |
|---|---|
| time | O(n) — one comparison per element, no early exit possible |
| space | O(1); the generic version borrows instead of copying |

## What breaks

- **The empty slice.** `arr[0]` panics; `.unwrap()` on the result panics; an `unwrap_or(0)`
  silently invents a maximum that is not in the data.
- **All-negative input.** A `let mut max = 0` initialiser returns 0 for `[-5, -3]`. The
  `Option` version cannot make this mistake, and the test covers it.
- **Duplicates.** `max()` returns the *last* maximum; for `i32` that is invisible, for a
  custom `Ord` with equal-but-distinguishable values it decides which one you keep.
- **Floats.** `f64::NAN` breaks `Ord`; using `partial_cmp().unwrap()` panics on NaN, and
  ignoring it returns whichever value came first.
- **Very large slices.** This is O(n) with no short-circuit — if the data is sorted, a
  binary search would be O(log n), which is the point where the question changes.

## Follow-ups

1. **`max_by_key`** for the real shape of the question ("the longest word", "the newest
   entry") where the ordering key is not the value itself.
2. **`f64` handling** with an explicit NaN policy (`total_cmp`, or `Result` on NaN), which is
   where most "find the max" production bugs live.
3. **`max_and_index`** returning `Option<(usize, &T)>` so the caller can report *where* the
   maximum was, which is what monitoring code actually needs.

## Drills

[`W10`](../../README.md#w10--iterator-laziness-and-its-cost) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original was a fourteen-line function with an `is_empty` early return and an `arr[0]`
seed — correct, and impossible to distinguish from the buggy variants without a test. It now
delegates to `iter().max()`, gained a generic borrowed version, and has seven tests including
all-negative input and the `i32::MIN` sentinel case.
