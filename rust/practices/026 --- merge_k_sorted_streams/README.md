# 026 · Merge k sorted streams

A lazy `k`-way merge over iterators: one heap entry per live stream, one item of lookahead per stream, and a
tie-break that makes the output reproducible. The alternative — concatenate and sort — is three lines and uses
memory proportional to the whole input, which is the trade this item exists to make visible.

## Problem

- `MergeK::new(sources: Vec<I>)` takes `k` already-sorted iterators and produces one sorted iterator.
- Memory is O(k): at most one buffered item per stream, never the whole input.
- Equal values across streams come out in **stream order** (lower index first), so the output is stable.
- An exhausted source is dropped from the heap rather than polled forever.
- Counters for items produced and items pulled, so "it streams" is measurable.

## Interface

```rust
pub struct MergeK<T, I: Iterator<Item = T>>;

impl<T: Ord, I: Iterator<Item = T>> MergeK<T, I> {
    pub fn new(sources: Vec<I>) -> Self;
    pub fn next_with_source(&mut self) -> Option<(T, usize)>;  // (value, stream index)
    pub fn live_streams(&self) -> usize;
    pub fn produced(&self) -> usize;
    pub fn pulled(&self) -> usize;
}

impl<T: Ord, I: Iterator<Item = T>> Iterator for MergeK<T, I> { type Item = T; /* + size_hint */ }

pub fn merge_k<T: Ord, I: Iterator<Item = T>>(sources: Vec<I>) -> MergeK<T, I>;
pub fn merged_into_vec<T: Ord, I: Iterator<Item = T>>(sources: Vec<I>) -> Vec<T>;
```

## Why this design

1. **A heap of heads is the whole idea.** Pop the smallest head, emit it, refill from the stream it came from
   and push the replacement. The heap never holds more than one item per stream, so merging two sorted 1 GB
   files costs two items of memory; `concat` + `sort` costs 2 GB. The price is O(log k) per item instead of a
   single pass, which is the right trade whenever `k` is small — which is always, in practice.
2. **The lookahead is one item per stream, and that is a test, not a promise.** Yielding an item forces the
   merge to read the stream's next item immediately, so a source sees exactly `produced + k` reads: `k` at
   construction, then one per item produced. `no_stream_is_read_more_than_one_item_ahead` wraps every source in
   a counting iterator and asserts that identity **at every step** of a 1000-item merge, because "this is
   streaming" is the claim that silently stops being true after a refactor.
3. **The key is `(value, index)`, not `value`.** A heap of bare values has no tie-break, so the order of equal
   items depends on `BinaryHeap`'s internal sift — not a contract, and free to change between versions. Carrying
   the stream index makes ties resolve to the lower index, which is both deterministic and the useful answer
   (items from the primary source win over items from the replica).
4. **`Reverse` because `BinaryHeap` is a max-heap.** One wrapper, no comparator, no `Ord` implementation on a
   newtype: `BinaryHeap<Reverse<(T, usize)>>` pops the minimum. This is the idiom to reach for before writing
   a custom `Ord`.
5. **An exhausted source is retired.** `refill` stores `None` on the first `None` from a source, dropping the
   iterator. A merge over a thousand short streams therefore shrinks its heap as they die, instead of calling
   `next()` on dead iterators for the rest of the run — which for a `BufReader`-backed source is real I/O.
6. **`size_hint` is honest rather than optimistic.** The buffered heads are an exact lower bound and each
   source's own upper bound is added on top; if any source is unbounded, so is the merge. `collect()` uses this
   to reserve once.

## Complexity

| operation | time | space |
|---|---|---|
| `new(k sources)` | O(k) reads, plus O(k) heap construction | O(k) |
| each `next()` | O(log k) — one pop, one push | O(1) extra |
| whole merge | O(n log k) for n items | O(k) |
| vs `concat` + `sort` | O(n log n), but needs all n items in memory at once | O(n) |

`k = 1` degenerates to a pass-through with an O(1) heap (and the test says so); `k = n` degenerates to a
selection sort at O(n log n) with n buffered items, which is the case this structure is *not* for.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Heap of bare values | equal items come out in `BinaryHeap` sift order, which is not stable or documented | `equal_values_keep_stream_order` |
| Max-heap without `Reverse` | the merge emits the largest item next: a reverse sort | `three_streams_merge_in_order` |
| Keeping exhausted streams in the heap | a `None` head sorts first and the merge emits garbage or ends early | `empty_streams_are_skipped_not_stalled_on` |
| Buffering all sources up front | O(n) memory, no longer a merge | `no_stream_is_read_more_than_one_item_ahead` |
| Refilling lazily on the *next* `next()` | the merge cannot know what competes next: output is out of order | the design: refill inside `next_with_source` |
| Deduplicating across streams | silently loses records when two sources legitimately share a key | `duplicates_across_streams_are_all_preserved` |
| Optimistic `size_hint` | `collect()` over-reserves by the whole input size | `size_hint_brackets_the_remaining_items` |

## Follow-ups

- **A loser tree instead of a heap** for `k > 64`: a heap does `2 log k` comparisons per item, a tournament
  tree does `log k` with better constant factors. The interesting part is what it costs in clarity.
- **`merge_by_key`**, for the log-merge case where each stream is sorted by timestamp but carries a different
  record type.
- **External merge sort** built on this: chunk, sort, spill, then merge `k` file cursors. That is the real use
  of the structure and the reason memory has to stay O(k).

## Drills

**W10 · Iterators, laziness and adapters.** Exercise: implement `MergeK` as `impl Iterator` only (no
`next_with_source`) and write the stability test — it becomes impossible to observe which stream an item came
from, which is why the extra method exists. Then replace the `Vec<Option<I>>` with `Vec<std::iter::Peekable<I>>`
and work out why that reads one item *more* per stream than the version here.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The C++ ladder has no
counterpart of this number (its 026 is a producer-consumer queue); the closest ancestor in spirit is the C++
item that merges sorted runs with `std::priority_queue`. Written for this item: the `(value, index)` key, the
retiring-source refill, the `size_hint` arithmetic, and the nine tests including the per-step read-count
assertion.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
