# 028 · Streaming deduplicator with bounded memory

Two generations of remembered keys, rotated in bulk. The point is not the data structure — it is the contract:
memory is bounded by `2 * capacity` **measured over a 10 000-key stream**, no first sighting is ever suppressed,
and the exact window of certainty is stated up front.

## Problem

- `observe(key)` → `Verdict::New` or `Verdict::Duplicate`, with memory bounded by `2 * capacity`.
- A key repeated while it is remembered is always suppressed; a key older than two generations may be
  re-emitted (a false negative, documented and tested).
- **No false positives**: a key that has never been seen is never reported as a duplicate.
- `contains(&self)` peeks without consuming, so a caller can ask "would this be dropped?" without changing it.
- Counters: new, duplicates, rotations, and the high-water mark of held keys.

## Interface

```rust
pub enum Verdict { New, Duplicate }
impl Verdict { pub fn is_new(self) -> bool; }

pub struct Stats { pub new: u64, pub duplicates: u64, pub rotations: u64, pub peak_held: usize }

impl<K: Eq + Hash + Clone> BoundedDeduplicator<K> {
    pub fn new(capacity: usize) -> Self;
    pub fn observe(&mut self, key: K) -> Verdict;
    pub fn contains(&self, key: &K) -> bool;   // &self: a peek cannot consume
    pub fn capacity(&self) -> usize;
    pub fn held(&self) -> usize;               // recent.len() + previous.len() <= 2 * capacity
    pub fn stats(&self) -> Stats;
}
```

## Why this design

1. **Unbounded exact dedupe is a memory leak with a nicer name.** A crawler that remembers every URL, or a log
   pipeline that remembers every request id, needs more memory every minute. Bounding what is remembered is not
   a compromise to apologise for — it is the only design that runs for a year. What must not be compromised is
   the direction of the error: this filter never *drops* something it has not seen.
2. **Two generations rotated in bulk, not an LRU.** An eviction per observation costs a heap, a linked list or
   an epoch queue (item 022's machinery). Rotating `recent` into `previous` and dropping the old `previous` is
   O(1) amortised, and it yields a window with a clean statement: a key is remembered for at least one full
   generation and at most two. `2 * capacity` is the memory bound that follows.
3. **The loss is stated, tested and bounded.** After `2 * capacity` further distinct keys the oldest one can be
   re-emitted: `two_generations_is_the_documented_limit` pins exactly that, so nobody has to infer it from the
   code when a downstream consumer sees a duplicate that "should have been" filtered.
4. **No Bloom filter, deliberately.** A Bloom filter would cut memory by ~10× and introduce false positives —
   items suppressed that were never seen, which is *data loss* in every pipeline that uses this. False negatives
   (a duplicate that reappears) are a quality bug; false positives (a record that vanishes) are an outage. The
   `previous` generation being a plain `HashSet` is the price of that asymmetry.
5. **`contains` takes `&self`.** A peek that mutates is how a debug endpoint changes production behaviour. The
   signature makes mutation impossible, and `contains_peeks_without_consuming` asserts the stats are untouched
   after ten peeks.
6. **Repeats cost nothing.** A key already in `recent` is rejected before `rotate_if_full` runs, so a stream of
   10 000 copies of one key holds one entry and rotates zero times — `repeats_do_not_consume_the_budget`.
7. **`capacity == 0` is the one explicit branch.** Two generations of size zero would otherwise hold one key
   each; "deduplication disabled" must hold none. Every other capacity falls out of `rotate_if_full`.

## Complexity

| operation | time | space |
|---|---|---|
| `observe`, duplicate | O(1) expected — two hash lookups | O(1) |
| `observe`, new | O(1) expected; O(capacity) once per generation to retire it | O(capacity) per generation |
| rotation | O(1) — `mem::take`, then `reserve` keeps the buckets | — (the old generation is dropped) |
| `contains` | O(1) expected | — |
| total | — | **≤ 2 × capacity keys, always** |

The bucket arrays are reused across rotations (`reserve` after `take`), so a long stream does not malloc per
generation — which matters when the rotation happens every `capacity` items of a hot loop.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Remembering everything | memory grows without bound: the thing this item exists to prevent | the design: two generations |
| One set, cleared on overflow | the window collapses to `capacity` keys and a whole generation is lost at once | `a_full_generation_window_is_exact` |
| Bloom filter for `previous` | false positives: unseen records silently dropped | the design: plain `HashSet`, loss documented |
| Checking membership after inserting | every key is its own duplicate | `the_first_sighting_is_new_and_a_repeat_is_a_duplicate` |
| Rotating *after* inserting | `recent` holds `capacity + 1` keys, and the bound becomes `2 * capacity + 1` | `memory_stays_within_two_generations_over_a_long_stream` |
| Counting duplicates against the budget | a hot key evicts the whole generation it lives in | `repeats_do_not_consume_the_budget` |
| `contains(&mut self)` | a monitoring peek changes what the pipeline drops | `contains_peeks_without_consuming` |
| Promising an exact window | the guarantee is "at least one generation, at most two" — the honest statement | `two_generations_is_the_documented_limit` |
| `capacity == 0` panicking or retaining one key | "dedupe off" either crashes or leaks | `zero_capacity_remembers_nothing_and_suppresses_nothing` |

## Follow-ups

- **Adaptive capacity**: watch `duplicates / new` and grow or shrink the generations. The hard part is that a
  shrinking window silently re-emits keys that were being suppressed — the trade-off is in the metric, not the
  code.
- **A counting filter** (Count-Min sketch) for "was this seen more than k times", which is what a rate limiter
  actually wants instead of a yes/no.
- **Persist the generations** across restarts (a snapshot of `previous` + `recent`), which turns the memory
  bound into a startup-time bound and is the real production question for a crawler.

## Drills

**P03 · Memory bounds and streaming algorithms.** Exercise: set `capacity` to 1 and predict, on paper, the
exact sequence of verdicts for `a b a b a b` — then check against the code (every new key rotates, so `a`
alternates). Then make `previous` a 64-bit hash bitmap and count how many of the 2000 observations in
`agrees_with_an_unbounded_set_when_the_window_covers_the_key_space` now disagree.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The technique is the
"current + previous" set rotation used by crawler front-ends and log samplers; the C++ item of this number is a
different artefact, so nothing is shared. Written for this item: the `Verdict`/`Stats` API, the `&self` peek,
the measured `peak_held` bound, and the nine tests including the unbounded-set oracle.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
