# 025 · Top-k frequent

Count with a map, select with a heap bounded to `k`: O(n + d log k) instead of sorting every distinct value.
A reference implementation ships beside it so "the fast one is also correct" is a seeded cross-check rather than
a hope — and that cross-check is what caught the tie-break bug described below.

## Problem

- `top_k_frequent(&[i64], k) -> Vec<(usize, i64)>` returns `(count, value)` pairs, ordered by **count
  descending** and then by **value ascending**.
- `k == 0` and an empty input return an empty vector, not a panic.
- Ties are broken deterministically by value, because `HashMap` iteration order is randomised per process — an
  output that depends on it is an output that changes between runs.
- `top_k_frequent_by_sort` is the two-line reference (count, sort, truncate) used by the cross-check.

## Interface

```rust
pub type Counted = (usize, i64);   // (count, value)

pub fn top_k_frequent(values: &[i64], k: usize) -> Vec<Counted>;          // O(n + d log k)
pub fn top_k_frequent_by_sort(values: &[i64], k: usize) -> Vec<Counted>;  // O(n + d log d), reference
```

## Why this design

1. **Two passes, because the second one is cheaper than it looks.** Counting is O(n). Selecting the top `k`
   from `d` distinct values with a heap is O(d log k); sorting them all is O(d log d). For the case this exists
   for — `k = 10` against thousands of distinct values — the heap does a tenth of the comparisons.
2. **The heap's ordering is the inverse of the output ordering on *both* keys.** The output is count descending
   then value ascending, so the element to evict is count ascending then value **descending**:
   `Reverse((count, Reverse(value)))`. The first version of this file inverted only the count, so among equal
   counts it evicted the *smallest* value and kept the largest — the output was still internally consistent, so
   only the cross-check against the reference implementation noticed.
3. **The reference implementation is part of the item, not a comment.** `top_k_frequent_by_sort` is obviously
   correct and slower; asserting the two agree across five values of `k` on 500 seeded samples is what turns
   "the optimisation is equivalent" into a test. It is also how the bug above was found, which is the argument
   for writing it.
4. **The tie-break is a documented contract, not an emergent property.** `(count, value)` with `value` ascending
   means two runs on the same input produce byte-identical output regardless of hash seed. Without it, the
   output is "some order" and every consumer that compares results is flaky.
5. **`k == 0` returns empty rather than panicking.** A caller that computes `k` from configuration should not
   need a special case for zero, and an empty answer is the correct answer for "the top zero".
6. **`i64` keys, `usize` counts.** Negative values are ordinary keys; the value's ordering is only ever used as
   a tie-break, where ascending is what a caller expects (smaller id first).
7. **`with_capacity(k)` on the heap.** The heap never exceeds `k` entries, so the allocation is exact and the
   memory is O(k) regardless of the input size — which is the reason to use this over `sort` in the first place.

## Complexity

| step | cost |
|---|---|
| counting | O(n) expected, O(d) memory |
| bounded heap | O(d log k) time, O(k) memory |
| final sort | O(k log k) — needed because a heap is not sorted |
| total | O(n + d log k), versus O(n + d log d) for the reference |
| worst case | `d == n` (all distinct) and `k == d`: both are O(n log n), and the heap wins only when `k ≪ d` |

The honest limit: when `k` approaches `d`, the bounded heap is a slower sort. The item keeps both so the
tradeoff is visible instead of assumed.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| A max-heap of all counts | it is the full sort in disguise: no memory advantage, same time | the design; `with_capacity(k)` never grows past `k` |
| Inverting only the count in the heap key | among equal counts, the *smallest* value is evicted and the largest kept | `the_bounded_heap_agrees_with_the_sort_reference` (this is how the bug was found) |
| No tie-break | the output order changes between runs, because the hash seed does | `ties_are_broken_by_value_ascending` |
| Sorting ascending by count | the least frequent values come first | `counts_and_orders_by_frequency` |
| Panicking on `k == 0` | a configured zero crashes a request | `zero_k_and_empty_input_are_empty_not_panics` |
| Assuming all values are positive | `-1` sorts oddly or is dropped by an unsigned key | `negative_values_are_ordinary_keys` |
| Truncating before sorting | the `k` kept are not the `k` most frequent | `the_bounded_heap_agrees_with_the_sort_reference` (five values of `k`) |

## Follow-ups

- **A streaming variant** (`TopK::observe(value)` keeping both counts and heap), for an input that arrives over
  time rather than as a slice. The heap then needs the counters to be decremented on eviction, which is a
  different data structure (a count-of-counts table) — worth writing next to this one for comparison.
- **Generic over the key** with `T: Eq + Hash + Ord`, so the same code serves `&str` keys from a log parser.
- **`min_count` pruning** for heavy hitters: the Misra–Gries algorithm gives an approximate answer in O(k)
  memory with no counting map at all.

## Drills

**W06 · Sorting, heaps and `Ord`.** The item is the drill's "does the heap's order match the output's order?"
question, answered the hard way: write the key, then write the tie-break test, then cross-check against a
reference. Exercise: remove the inner `Reverse` and predict which test fails before running it; then add a third
tie-break key (say, insertion order) and work out what it costs to keep the heap consistent with it.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The C++ ladder's item 013 is
the same problem with an explicit `priority_queue`; this version leans on `Reverse` for the inversion and keeps
the reference implementation as a test oracle. Written for this item: the `Counted` pair type, the documented
tie-break, the seeded cross-check over five values of `k`, and the eight tests in total.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
