# 013 — Top-K frequent elements

## Problem

Given a stream of tokens, keep the K most frequent ones. Count as they arrive; answer on demand,
deterministically, without ever holding the whole stream. K is fixed at construction and may be
larger than the vocabulary, or zero.

## Interface

```cpp
struct Frequency { std::string value; std::size_t count; };   // owns the value

bool ranks_before(const Frequency&, const Frequency&);        // count desc, then value asc

enum class Method { kHeap, kSort, kNthElement };

class TopK {
    explicit TopK(std::size_t k);
    void add(std::string_view token);
    std::size_t distinct() const;      // vocabulary size -- the memory bound
    std::uint64_t adds() const;        // stream length
    std::size_t k() const;
    std::vector<Frequency> top(Method method = Method::kHeap) const;   // const, repeatable
};
```

`top()` returns at most `k` entries in `ranks_before` order, and it is `const`: selection works on
a copy, so querying never disturbs the counts.

## Why this design

**Counting and selection are separated.** `unordered_map<std::string, std::size_t>` gives O(1)
amortised counting with memory bounded by the *vocabulary*, which is what `distinct()` reports.
Selection is a second, independent problem with three honest answers, and one of them is the
choice under test.

**Three implementations, compared for equality.** `Method::kSort` is the obvious O(n log n)
answer and doubles as the oracle; `Method::kHeap` is the O(n log k) answer worth writing by hand;
`Method::kNthElement` is `std::nth_element` plus a sort of the surviving prefix. Every test asserts
the three agree *element for element*, so a comparator written the wrong way round cannot pass:
the heap path would silently return the K least frequent tokens.

**`ranks_before` is a total order, not a count comparison.** Ties are broken by value, ascending.
Without that, the output is whatever `unordered_map` iteration order happens to be — stable within
a run, different across libraries and runs, and impossible to assert on. The tie test deliberately
gives four tokens count 1 each so the *only* thing deciding the answer is the tie-break.

**The heap holds the worst candidate on top.** `std::priority_queue` keeps the greatest element
under its comparator on top, so ranking "best" as "less" makes the top the entry to evict. Each
`add` pushes and then pops once if the heap overflowed, which handles the brand-new-token-loses
case and the brand-new-token-wins case identically. No `if (candidate > worst)` pre-check is
needed, and the version without one cannot get the tie case wrong.

**The comparator is inverted only once, in a named type.** `WorstFirst` exists so the inversion has
a name and a comment; scattering `left.count < right.count || (== && left.value > right.value)`
through the algorithm is how the K least frequent case ships.

**Selection is on a copy, and the answer is sorted at the end.** `nth_element` leaves the prefix in
unspecified order and the heap drains in heap order, so the final `std::sort` is what makes the
answer comparable — and it is also what makes the three-method equality test meaningful.

## Complexity

| operation | `kHeap` | `kSort` | `kNthElement` |
|---|---|---|---|
| `add` | O(1) avg. hash, then O(1) | O(1) avg. | O(1) avg. |
| `top(d)` over `d` distinct | O(d log k) | O(d log d) | O(d) avg. |
| space | O(d + k) | O(d) | O(d) |
| repeatable answer | yes | yes | yes (works on a copy) |

With a million distinct tokens and K = 10 the heap does roughly 10 comparisons per candidate after
a cheap early-eviction check, against ~20 for the full sort; the constant factors make the real
win smaller than the exponent suggests, which is why the `kSort` path stays in the code as the
readable reference. `nth_element` wins when K is a large fraction of the vocabulary.

Memory note: the counter never retains tokens beyond its distinct vocabulary, but the vocabulary
itself is unbounded. On an adversarial stream (every token unique) this grows linearly — the
bounded-memory variant is item 038's problem, and the honest answer there is sketching

## What breaks

* **The comparator the wrong way round.** `ranks_before(right, left)` compiles, runs, and returns
  the K *least* frequent tokens. Nothing throws; the answer is simply inverted. Caught here by the
  heap-vs-sort equality test, which is the reason that test exists. (It caught exactly this bug in
  the first draft of this item.)
* **Breaking ties with nothing.** `if (a.count < b.count)` as the comparator makes the answer
  depend on `unordered_map` iteration order, so the output is unreproducible across runs — and
  `std::sort` on equal keys is not stable either, so even one run can reorder between calls.
* **`kSort`-only thinking on a big vocabulary.** The full sort is correct and O(d log d); with a
  million distinct tokens and K = 10 that is ~O(20M) comparisons for ten answers.
* **`nth_element` at `begin + k` when `k == d`.** `nth_element(first, last, last)` is legal, but
  `begin + d + 1` is not — one off the end is UB, and it reads as a plausible "top K+1" idea.
* **Answering from the map directly.** Building the answer by iterating the map and stopping after
  K entries is O(vocabulary) time per query and unordered; `top()` costs O(d log k) and is stable.
* **Destructive selection.** Running `nth_element` on the live container (or on a map's nodes)
  makes the count of a *query* depend on the number of previous queries — the repeatability test
  fails the moment selection stops working on a copy.
* **`k == 0`.** A heap of capacity 0 must never be pushed into "then popped if over"; the loop
  handles it because push-then-pop with `wanted == 0` empties immediately, but a pre-sized
  `std::vector<Frequency> out(k)` plus `std::copy` would write nothing and still return garbage
  entries if resized later. `test_k_edges` pins both ends.

## Drills

* [`S04`](../../README.md#s04--container-choice-lab) — extend the counter with a `remove(token)`
operation and decide what "top K of a sliding window" should mean; measure the heap path against
recomputing from scratch every 1000 events. *
[`S06`](../../README.md#s06--iterators-and-iterator-categories) — replace the `unordered_map`
with a sorted `std::vector` of running counts (`lower_bound` to find the slot) and compare on a
40-token vocabulary: the cache behaviour usually beats the hashing on tiny alphabets, and the
crossover is the interesting number. * Sketch the bounded-memory version: Misra-Gries with `m =
k - 1` counters, then argue about the guarantee it gives (over-estimates only, never misses a
true top-K) and find a stream where a naive "drop the minimum" window gets it wrong.

## Provenance

No seed snippet existed for this one — the ladder reserved the number as `action = "new"`.
Ladder: `013`, tier T1, drills `S04`.
Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).

(Misra-Gries / count-min), not a bigger map.
