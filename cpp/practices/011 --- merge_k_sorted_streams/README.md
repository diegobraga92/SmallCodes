# 011 — Merge k sorted streams

## Problem

Given `k` ascending streams, produce one ascending stream. The naive answer — read them all into
a vector and sort — is O(n log n) time and O(n) memory, and it cannot merge streams that do not
fit in memory or do not end. The answer that matters keeps one value per stream and pulls only
what the consumer asks for: O(n log k) time, O(k) memory, and no speculative reading.

## Interface

```cpp
class IntStream {                       // what a stream must provide
    virtual std::optional<int> next() = 0;   // nullopt when exhausted, and thereafter
    virtual std::size_t pulls() const;       // call counter, for tests
};

class MergeStream {
    explicit MergeStream(std::vector<IntStream*> streams);  // borrowed, not owned

    std::optional<int> next();          // the next smallest value across all streams
    std::optional<int> peek() const;    // look without consuming
    std::optional<std::size_t> peek_source() const;  // which stream wins the next tie
    std::size_t buffers() const noexcept;    // heads in memory: never more than k
    std::size_t stream_count() const noexcept;
};

std::vector<int> drain(MergeStream&);   // the eager path, for callers that want it all
```

## Why this design

**The heap holds heads, not data.** At most one `Node{value, stream}` per live stream sits in a
`std::priority_queue`, so memory is O(k) regardless of how long the streams are.
`test_memory_stays_bounded_by_k` pulls 300 values through a 6-stream merge and asserts
`buffers() <= 6` after every single pull.

**One pull per output.** `next()` pops the winner and refills *only that stream*. Nothing
speculative happens: the merge never asks a stream for a value it does not immediately need.
That is testable, so it is tested — `test_laziness_one_pull_per_output` asserts that
construction costs exactly `k` pulls, that one `next()` adds exactly one more, and that each
stream ends up pulled `length + 1` times.

**The `+1` is real and worth naming.** A pull interface with no `has_next()` can only learn that
a stream is exhausted by asking. So every stream pays one wasted call over its lifetime. Making
the test assert `pulls == size + 1` documents the cost instead of hiding it, and would fail
immediately if someone "optimised" the merge by peeking twice.

**Ties break on the stream index, deliberately.** `std::priority_queue` gives no order between
equal keys, so without a tiebreak the output order of equal elements would depend on heap
internals and compiler version. `Greater` compares `(value, stream)` and `peek_source()` makes
the decision observable — `test_ties_go_to_the_lowest_stream_index` pins the sequence.

**Streams are borrowed.** `MergeStream` stores `IntStream*`: it is a *view* over producers it
does not own. Owning them would mean `unique_ptr` semantics the caller may not want (the same
stream could feed two merges), and would make stack-allocated test streams impossible.

**Exhaustion is sticky.** `VectorStream::next()` returns `nullopt` forever once drained, and the
merge relies on that: an exhausted stream is simply never refilled, so it silently drops out of
the heap. A stream that resumed producing after returning `nullopt` would break the merge's
"ascending output" guarantee, and the contract says so.

## Complexity

| operation | time | notes |
|---|---|---|
| construction | O(k) | one probe per stream, one heap build |
| `next` | O(log k) | one pop, at most one push |
| `peek` / `peek_source` | O(1) | reads the heap root |
| `drain` (n values) | O(n log k) | versus O(n log n) for read-all-then-sort |
| memory | O(k) | one head per live stream |

The comparison count is the real win: merging 32 streams of 40 values takes ~2 heap operations

## What breaks

* **No tiebreak on equal keys.** Output stays sorted, so the value test passes — but the
  relative order of equal elements changes with heap layout, which is why
  `peek_source()` exists and the tie test asserts stream indices rather than values.
* **Refilling every stream after each output.** Correct values, `k` times the pulls:
  `test_laziness_one_pull_per_output` reads `pulls == 4` where a refill-all merge reports 12.
* **Draining the inputs in the constructor.** Also correct, and O(n) memory: `buffers()` would
  report the total element count instead of the stream count after construction.
* **Owning the streams** (`std::vector<std::unique_ptr<IntStream>>`). Then the tests cannot pass
  `&a, &b, &c` for stack objects, and two merges cannot share one producer.
* **Assuming `nullopt` is temporary.** A source that yields values again after reporting
  exhaustion silently drops those values, because the merge never refills a stream it believes
  is done — the output stays sorted, just incomplete.
* **Storing `Node{value, stream}` without the stream index.** The winner cannot be refilled, so
  the merge either stalls (skipping a stream forever) or must search for which stream the value
  came from, turning O(log k) into O(k).

## Drills

* [`S04`](../../README.md#s04--container-choice-lab) — replace the `priority_queue` with a
linear scan over `k` heads and measure the crossover point where the heap stops paying for
itself. * Merge streams of *records* sorted by a key, so the tiebreak must compare a payload;
decide whether equal keys should preserve stream order (stability) or be arbitrary. * Add
`MergeStream::skip_until(int threshold)` and re-check the laziness assertions: the jump must
still pull at most one value per stream.

## Provenance

No seed snippet: the manifest reserves this row as `action = "new"`. Drill `S04` reads
`refreshers/08_containers.cpp`, but that chapter is background for the drill, not the source of this
item — the k-way merge with a heap per stream was written for the ladder. Ladder: `011`, tier T1.
Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).

per output, where sorting the 1280 values would take ~10 comparisons each.
