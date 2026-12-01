# 012 — Streaming median

## Problem

Report the median after every insert, with the whole stream available one value at a time.
Sorting on each query is O(n log n) per insert; keeping a sorted vector is O(n) per insert from
the shifting. Both are avoidable, because a median does not need the middle *element* — it needs
the **boundary between the lower and upper halves**.

## Interface

```cpp
class MedianTracker {
    void add(int value);                         // O(log n)
    std::optional<double> median() const;        // O(1); nullopt when empty
    std::size_t size() const noexcept;
    bool empty() const noexcept;
    int lower_max() const;                       // the boundary from below
    int upper_min() const;                       // the boundary from above
    bool invariant_holds() const;
};
```

## Why this design

**Two heaps, not one sorted sequence.** `lower_` is a max-heap over the smaller half
(`top()` is its largest element), `upper_` is a min-heap over the larger half (`top()` is its
smallest). The median is then `lower_.top()` alone, or the mean of the two tops. Nothing else is
ever examined.

**The invariant has two halves, and both are needed.** *Shape*: `lower.size() == upper.size()`
or `lower.size() == upper.size() + 1`. *Order*: every value in `lower_` is <= every value in
`upper_`. A tracker that satisfies only the shape returns a plausible-looking median from a
partitioned-wrong stream, and no test that checks only counts would notice — so
`invariant_holds()` checks order explicitly, after every insert, in every test.

**One move rebalances.** An insert changes one side's size by one, so the imbalance is at most
two; a single `pop`+`push` across the boundary restores the shape. That is why insertion is
O(log n) instead of the O(n) of re-partitioning, and why `rebalance()` is three lines.

**Which half keeps the odd extra is documented.** `lower_` may hold one more than `upper_`, and
`median()` reads that asymmetry (`lower_.size() > upper_.size()`) to decide between one value and
a mean of two. Flip the convention in `rebalance()` without flipping it in `median()` and the
result is silently the wrong side of the boundary.

**The mean is computed in `double`.** `(a + b) / 2` on `int` overflows for two large values and
truncates for an odd sum. Casting each side before adding fixes both, and the overflow test uses
`INT_MAX` and `INT_MAX - 1` to prove the median is exactly `2147483646.5` rather than a negative
number.

**The invariant checker lives in the class because `priority_queue` does not iterate.** To verify
the order property the heaps must be copied out — `drain()` takes its argument by value, so the
real heaps are untouched and the check is a const member.

## Complexity

| operation | time | notes |
|---|---|---|
| `add` | O(log n) | one heap push plus at most one move across the boundary |
| `median` | O(1) | one or two `top()` reads |
| `lower_max` / `upper_min` | O(1) | the boundary values |
| space | O(n) | each value lives in exactly one heap |

The alternatives for comparison: sort-per-query is O(n log n) per insert; a sorted `std::vector`
is O(n) per insert (the `memmove` is fast, which is why it wins for small `n`); a two-heap
tracker is O(log n) per insert with worse constants and a bigger footprint, and wins as `n`
grows. Below a few hundred elements the sorted vector is the better answer — the asymptotic

## What breaks

* **Rebalancing in only one direction.** With `upper_` allowed to grow, `median()` reads
  `upper_.top()` as if it were the lower boundary and returns a value above the true median.
  `invariant_holds()` fails on the shape check immediately.
* **A shape-only invariant.** A tracker that keeps the sizes right but partitions wrong (say,
  comparing against `upper_.top()` before the first rebalance) passes the count check and fails
  the order check — which is why both are asserted, on every insert, in the 2000-step property
  test.
* **`(lower_.top() + upper_.top()) / 2` in `int`.** For `INT_MAX` and `INT_MAX - 1` this is
  signed overflow (UB) and the result is nonsense; `test_large_values_do_not_overflow` pins the
  exact expected double.
* **`top()` on an empty heap.** `median()` on an empty tracker, or `lower_max()` before any
  insert, is UB rather than an exception — hence `std::optional` for the one call that must
  handle emptiness, and the documented precondition on the two boundary accessors.
* **Forgetting the shape check in `median()`.** Reading `upper_.top()` when `upper_` is empty
  (odd count with the extra in `lower_`) is the crash the `lower_.size() > upper_.size()` branch
  prevents.
* **`drain()` taking its argument by reference.** Every call to `invariant_holds()` would empty
  the heaps it is checking — a checker that destroys the state it validates. The by-value
  parameter is the fix, and it is why the function is `static`.

## Drills

* [`S04`](../../README.md#s04--container-choice-lab) — sliding-window median: heaps cannot
delete, so you need lazy deletion (a second `unordered_map` of removed values) or two
`std::multiset`s. Implement both and compare what `invariant_holds()` has to check. *
[`S05`](../../README.md#s05--string_view-tokenizer) — generalise to any quantile `q`. Decide
whether the same two-heap structure works for q = 0.9 (it does not stay balanced) and what
replaces it. * Store `double` values instead of `int` and re-examine the average: no overflow,
but `NaN` breaks the partition (`value <= top()` is false for NaN), so decide what the contract
should be.

## Provenance

No seed snippet: the manifest reserves this row as `action = "new"`. Drills `S04` and `S05` read
`refreshers/08_containers.cpp`, but those chapters are background for the drills, not the source of
this item — the two-heap median was written for the ladder. Ladder: `012`, tier T1.
Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).

argument is not the whole argument.
