# 008 — Two sum

## Problem

Given `&[i32]` and a target, return the indices of two elements that add to it. O(n) is the
expected answer; O(n²) is the answer that gets you asked "can you do better", and sorting is
the answer that quietly loses the indices.

## Interface

```rust
two_sum(nums: &[i32], target: i32) -> Option<(usize, usize)>   // indices, ascending
```

## Why this design

1. **One pass with a `HashMap` from value to index.** The brute force is O(n²); sorting plus
   two pointers is O(n log n) and throws away the original positions (you would have to carry
   `(value, index)` pairs and then re-sort the answer). The map is O(n) time, O(n) space, and
   keeps the indices for free.
2. **Look up before inserting.** The order is the whole correctness argument: checking
   `target - value` among *previously seen* values means an element can never pair with
   itself, so `[3, 2]` with target 6 is `None` rather than a false positive — the bug that a
   `nums.contains(target - n)` solution ships.
3. **`i64` lookup key.** `target - value` overflows `i32` for `target = i32::MAX` and
   `value = -1`: a panic in debug, a wrap to `i32::MIN` in release, i.e. a correct answer
   turning into a wrong one depending on the build profile. Widening the key costs one
   instruction and removes the case.

## Complexity

| | |
|---|---|
| time | O(n) expected — one hash lookup and one insert per element |
| space | O(n) for the map |
| worst case | O(n²) if every key collides (adversarial hashing; `std`'s SipHash mitigates it) |

## What breaks

- **Using one element twice.** `[3, 2]`, target 6. Insert-then-lookup returns `(0, 0)`; the
  test asserts `None`.
- **Integer overflow.** Covered above; the test uses `i32::MIN`/`i32::MAX` and a target of
  `-1`, plus `[i32::MAX, i32::MAX]` with target `-2`.
- **Duplicate values.** The map keeps the *first* index for a repeated value, so `[3, 3, 3]`
  with target 6 answers `(0, 1)` — correct, and worth stating because a reader may expect
  `(1, 2)`.
- **Index order.** The pair is always ascending because the match is looked up in the past;
  a caller that assumes `(smaller, larger)` is safe, and the property test asserts it.
- **More than one valid pair.** The function returns the first one it can find in one pass,
  not the lexicographically smallest — a different requirement, and a different function.

## Follow-ups

1. **`two_sum_all`** returning every disjoint pair, which needs a different traversal (and a
   decision about overlapping pairs).
2. **Sorted input:** two pointers, O(n) time and O(1) space — the answer when the array is
   already sorted and the indices are not required.
3. **Generic over the numeric type** (`i64`, `f64` with a tolerance) — the `i64` widening in
   the key becomes unnecessary once the type is already wide.
4. **Streaming version** over an `Iterator<Item = i32>` for input that does not fit in memory;
   the map becomes the only state, and the answer is "indices" in arrival order.

## Drills

[`W10`](../../README.md#w10--iterator-laziness-and-its-cost) (the cost of `collect`
versus a one-pass iterator) in [§5](../../README.md#5-theory-drills).

## Provenance

The original had seven hand-written cases and printed `✅ PASS` / `❌ FAIL` — it could not fail
a build, and its `HashMap<i32, usize>` would overflow on extreme targets. It is now six tests,
including a property test that checks every result against a quadratic oracle and confirms
`None` really means "no pair exists".
