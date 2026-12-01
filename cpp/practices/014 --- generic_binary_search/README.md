# 014 — Generic iterator-based binary search

## Problem

Write `lower_bound` from scratch, generic over the iterator category and over the comparison:
return the first position in a partitioned range where a value could be inserted, without ever
assuming the element type equals the probe type. Then answer the question `lower_bound` does not
answer — "is it there?" — without introducing the off-by-one that half the codebase does.

## Interface

```cpp
template <std::random_access_iterator It, class T, class Compare = std::less<>>
constexpr It lower_bound(It first, It last, const T& value, Compare cmp = {});

template <std::forward_iterator It, class T, class Compare = std::less<>>
It lower_bound_forward(It first, It last, const T& value, Compare cmp = {});

template <std::forward_iterator It, class T, class Compare = std::less<>>
bool contains(It first, It last, const T& value, Compare cmp = {});
```

Both bounds are constrained by concepts, `T` is deduced separately from `It::value_type`, and the
comparator defaults to the transparent `std::less<>` so a `std::string_view` can probe a
`std::vector<std::string>` without constructing a `std::string`.

## Why this design

**A partition point, not a lookup result.** `lower_bound` returns *where* the value belongs. It
says nothing about whether it is present. The test suite pins both halves of that: index 3 for a
probe that is absent, and `end()` for a probe past the end. `contains()` is the adapter that
answers the other question, and it needs *both* comparison directions
(`!cmp(value, *hit)`) because a one-directional check would report a value smaller than everything
in the range as present.

**`first + (last - first) / 2`, never `(first + last) / 2`.** With `int` indices the sum overflows
UB as soon as the array passes 2^30 elements; with unsigned indices it wraps to a position outside
the interval. The subtraction form cannot: `last - first` is bounded by the container size.
`test_the_midpoint_cannot_overflow` demonstrates the wrap with unsigned indices, where it is
defined behaviour and therefore observable instead of fatal.

**`while (count > 0)`, not `while (first <= last)`.** With an exclusive `last` the interval can be
empty, and `<=` would dereference `last`. The countdown form makes the empty case the loop's exit
condition rather than a special case.

**The comparator is applied in one direction only.** `cmp(*mid, value)` and nothing else. Written
that way, everything else is free: a reversed comparator (`std::greater<>`) searches a descending
range with no code change, and a transparent comparator enables heterogeneous lookup. Written as
`cmp(value, *mid)` the loop silently becomes an upper-bound-ish search that still passes some
tests, which is the worst failure mode available.

**Two overloads instead of one `if constexpr`.** The random-access version does O(log n) iterator
arithmetic; the forward version does O(log n) comparisons but O(n) `std::advance` calls. Merging
them behind `if constexpr` would hide that the forward path is asymptotically worse in the
constant that matters for a list, and the item exists to make that cost visible.

**`std::distance` and `std::advance`, not `+`.** `first + step` does not compile for a
`std::forward_list` iterator, and that is a feature: the compiler points at the line where the
assumption lives.

## Complexity

| version | comparisons | iterator steps | requires |
|---|---|---|---|
| `lower_bound` (random access) | O(log n) | O(log n) | `std::random_access_iterator` |
| `lower_bound_forward` | O(log n) | O(n) | `std::forward_iterator` |
| `std::lower_bound` (library) | O(log n) | O(log n) | forward, but quality-of-implementation |

For a `std::vector` the two are indistinguishable at the call site; for a `std::list` of 10^6
elements the forward version walks half a million nodes to save 20 comparisons, which is why the
standard requires forward iterators but not that the answer be fast. Sorted `std::vector` plus
binary search is the default; a list is only worth it when the insertion pattern dominates.

The library's `std::lower_bound` is the version to ship, and the item's job is to know why it is
correct: same partition point, same single-direction comparator rule, and a debug-mode check that
the range really is partitioned (`_GLIBCXX_DEBUG` turns a violated precondition into an assertion

## What breaks

* **Treating the iterator as "found".** `if (auto it = lower_bound(...))` does not compile (no
  boolean conversion), which is a small mercy; `if (it != end()) found = true;` followed by
  `*it` when the probe was absent is the real bug — the iterator is `end()`, and dereferencing it
  is UB that ASan reports at the read, far from the mistake.
* **`while (first <= last)`.** With exclusive `last`, the loop body dereferences `first == last`
  on the final iteration. Segmentation fault on an empty range; on a non-empty one it usually
  reads a valid element and returns a *wrong* answer instead, which is worse.
* **`(first + last) / 2`.** Signed overflow (UB) past 2^30 elements with `int` indices, unsigned
  wrap otherwise — and the wrap lands outside `[first, last)`, so the loop reads a foreign
  address. UBSan catches the signed version; nothing catches the unsigned one.
* **`count = step` vs `count -= step + 1` the wrong way round.** Swap the two branches and the
  loop either never terminates or terminates on a wrong index — the classic binary-search
  "infinite loop for absent values", which passes every hit-only test.
* **`cmp(value, *mid)`.** The loop still terminates and still returns a plausible index; it is
  `upper_bound` wearing `lower_bound`'s name. Duplicate runs then return the *last* equal element
  instead of the first, and `contains` breaks unit tests only when the probe equals an element.
* **`std::less<std::string>` for a `string_view` probe.** Compiles only with an implicit
  conversion, which means a heap-allocated `std::string` per probe — the whole point of a
  transparent comparator, lost.
* **Requiring random access for a list.** A hand-rolled `first + mid` fails to compile on
  `std::forward_list`, which is fine, but the "fix" of materialising the list into a vector costs
  O(n) to save O(n) — the algorithm was never the bottleneck.
* **Assuming the range is partitioned.** Binary search on unsorted data returns an arbitrary
  index and no diagnostic. `_GLIBCXX_DEBUG` turns the violated precondition into an assertion;
  in release builds nothing does.

## Drills

* [`S06`](../../README.md#s06--iterators-and-iterator-categories) — add `lower_bound` on a
*custom* forward iterator wrapper (item 016's type, once it exists) and check that the concepts
accept it; then add `operator+`/`operator-` and watch the random-access overload become viable.
* Write the `upper_bound` / `equal_range` pair on top of this loop and prove `equal_range ==
[lower_bound, upper_bound)` for 400 random probes; then explain why `std::equal_range` can be
written with one extra comparison per iteration instead of two calls. * Benchmark `lower_bound`
against `std::find` at n = 8, 64, 1024 on a sorted vector and find the crossover; the answer is
close enough to n = 8 that "binary search always" is worth doubting.

## Provenance

No seed snippet existed for this one — the ladder reserved the number as `action = "new"`.
Ladder: `014`, tier T1, drills `S06`.
Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).

instead of a wrong answer).
