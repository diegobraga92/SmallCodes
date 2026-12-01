# 012 — Custom iterator

## Problem

Implement `Iterator` by hand. `next` is the easy part; the question is whether the iterator
behaves like a built-in one — exact `size_hint`, staying finished after it ends, and not
overflowing at the edge of its range.

## Interface

```rust
EvenNumbers::new(max: u32) -> Self        // yields 2, 4, 6, … up to and including max
impl Iterator       for EvenNumbers       // Item = u32, exact size_hint
impl FusedIterator  for EvenNumbers       // None stays None
```

## Why this design

1. **A `u64` cursor over a `u32` bound.** `current += 2` in `u32` overflows when `max` is near
   `u32::MAX`: panic in debug, wrap to 2 in release — which turns a finished iterator into an
   infinite one, the worst possible failure for an iterator. The wider cursor makes the
   arithmetic total and keeps `Item = u32`.
2. **An exact `size_hint`.** `collect` reserves once from the hint; the default `(0, None)`
   makes it grow geometrically, so a two-million-item iterator pays ~20 reallocations and the
   copies that go with them. Computing `(max - next) / 2 + 1` is two subtractions.
3. **`FusedIterator`, declared not assumed.** Marking it documents the guarantee and lets
   adapters (`chain`, `zip`, `flatten`) stop probing after exhaustion. Without the marker the
   *behaviour* can still be fused, but nothing may rely on it.

## Complexity

| | |
|---|---|
| `next` | O(1) |
| `size_hint` | O(1) |
| full iteration | O(k) for k items, O(1) space |

## What breaks

- **Overflow at the top of the range.** `u32::MAX` is odd, so the last value is `u32::MAX - 1`;
  a `u32` cursor would then add 2 and wrap. The test asserts the hint for `max == u32::MAX`
  without iterating two billion times.
- **`max == 0` and `max == 1`.** The first candidate is 2, so both yield nothing — correct, and
  easy to get wrong by starting the cursor at the bound.
- **`0`.** Not yielded: the sequence is `2, 4, 6, …`, and a caller that wants 0 wants a
  different iterator. Documented on the type.
- **`size_hint` on a 32-bit target.** The count can exceed `usize::MAX` in principle; the
  `try_from(...).unwrap_or(usize::MAX)` keeps the hint honest instead of truncating.
- **`usize` vs `u32` in the hint.** Returning `(usize, Option<usize>)` from `u64` arithmetic is
  where a cast (`as usize`) would silently truncate on 32-bit.

## Follow-ups

1. **`DoubleEndedIterator`** so `next_back` yields the largest remaining even number — the
   natural way to test the `u32::MAX` edge without a 2-billion-step loop.
2. **`ExactSizeIterator`** once a `len()` is maintained alongside the cursor, which also makes
   `.rev()` O(1) to start.
3. **`&self` iteration** (`impl Iterator for &EvenNumbers`) for a stateless cursor type, so the
   same value can be iterated twice.
4. **Compare against `(2..=max).step_by(2)`**: the built-in range is the zero-code answer, and
   saying why a hand-written iterator is still worth writing (custom behaviour, `no_std`,
   laziness over a resource) is the interview answer.

## Drills

[`W06`](../../README.md#w06--stack-heap-box-rcrefcell) in [§5](../../README.md#5-theory-drills).

## Provenance

The original `next` was correct for small bounds and had no tests; the cursor was a `u32`, the
`size_hint` was the default, and nothing declared fusion. It now keeps a `u64` cursor, an exact
hint, `FusedIterator`, and seven tests including exhaustion, the `u32::MAX` edge and adapter
composition.
