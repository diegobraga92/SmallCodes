# 015 — Flatten a nested vector

## Problem

Turn `std::vector<std::vector<T>>` into a `std::vector<T>`, preserving row order and skipping
empty rows, in one pass and one allocation. Then do it again for a tree of arbitrary depth, where
each node carries its own values and any number of children, and produce the same pre-order
sequence without recursing.

Two questions are being asked under one title: *"how do I not pay for growth"* (the one-level
case) and *"how do I not pay for the call stack"* (the deep case).

## Interface

```cpp
template <class T>
std::size_t total_size(const std::vector<std::vector<T>>& nested);

template <class T>
std::vector<T> flatten_reserved(const std::vector<std::vector<T>>& nested);      // reserve + bulk insert
template <class T>
std::vector<T> flatten_push_back(const std::vector<std::vector<T>>& nested);     // no reserve: the counter-example
template <class T>
std::vector<T> flatten_moved(std::vector<std::vector<T>>&& nested);              // moves the elements out
template <class T>
auto joined(const std::vector<std::vector<T>>& nested);                          // std::views::join, borrows
template <class T>
std::vector<T> flatten_joined(const std::vector<std::vector<T>>& nested);        // materialise the view

struct Nested { std::vector<int> leaves; std::vector<Nested> children; };
std::size_t leaf_count(const Nested&);   // iterative
std::size_t depth(const Nested&);        // iterative
std::vector<int> flatten_recursive(const Nested&);  // pre-order, one frame per level
std::vector<int> flatten_iterative(const Nested&);  // pre-order, explicit work list
```

The four one-level versions exist to be *compared*, not because a production header would ship
all of them: the tests assert they return equal vectors and then count what each one cost.

## Why this design

**`reserve(total_size(...))` is the whole optimisation.** A `std::vector` that is grown one
`push_back` at a time reallocates geometrically; every reallocation copies the prefix that has
already been flattened. For 100 elements the test measures a strictly larger copy count for
`flatten_push_back` than for `flatten_reserved`, and `capacity()` overshoots `size()` — the test
asserts both, so the claim is measured on every run rather than trusted from the README.

**`insert(end, first, last)` instead of an inner `push_back` loop.** With capacity available the
bulk insert copies straight into uninitialised storage without a per-element growth check. It is
also the only form that can pick up a move iterator (`flatten_moved`) with no extra code.

**Two passes beat one pass with growth.** `total_size` walks the outer vector once; the insert loop
walks it again. The alternative — one pass with `push_back` — does less bookkeeping and more
copying, which is a bad trade for anything larger than a toy. The exception is a stream you cannot
walk twice, which is why `views::join` matters: it does the whole job in one lazy pass.

**`views::join` is the zero-allocation answer and it is not a free lunch.** It borrows the outer
container, so a view built from a temporary is immediately dangling; and `join_view` is not a
`sized_range`, so `size()` does not compile and `std::ranges::distance` is O(n). The test counts
copies through the view (zero) and then through `flatten_joined` (exactly n).

**Moving is a different trade from copying.** `flatten_moved` takes the nested vector by rvalue and
performs zero copies, one move per element. But the inner vectors keep their buffers, so this does
*not* reclaim memory, and it is only worth doing when `T` is expensive and the source is dead.

**Depth is the second half of the problem.** A recursive pre-order walk uses one stack frame per
level; measured under ASan in this repository, 5 000 levels pass and 20 000 abort with
`DEADLYSIGNAL`. `flatten_iterative` keeps the pending nodes in a `std::vector` and has no depth
limit, which is why `leaf_count` and `depth` are iterated too — a recursive `leaf_count` would
reintroduce the limit at the very line that exists to remove it.

**Children are pushed in reverse.** A LIFO work list reverses sibling order on its own; pushing
`rbegin()..rend()` restores declaration order. The test pins pre-order (`0 1 2 3` on a two-sibling
tree) precisely because level order (`0 1 3 2`) is the plausible wrong answer.

**`reserve`, never `resize`.** Reserving then inserting keeps `size()` honest; a resize would
default-construct every slot and then assign over it, doubling the work and narrowing the
requirements on `T` to DefaultInsertable.

## Complexity

| operation | time | allocations | extra memory |
|---|---|---|---|
| `total_size` | O(rows) | 0 | O(1) |
| `flatten_reserved` | O(n) copies | 1 (exact) | 0 slack |
| `flatten_push_back` | O(n) copies + O(n) reallocation copies | O(log n) | up to 2× the result |
| `flatten_moved` | O(n) moves | 1 (exact) | 0 slack |
| `joined` (view) | O(1) to build | 0 | 0 |
| `join_distance` | O(n) | 0 | 0 |
| `flatten_joined` | O(n) copies | 1 (exact) | 0 slack |
| `flatten_recursive` (tree) | O(n) | 1 | O(depth) call stack |
| `flatten_iterative` (tree) | O(n) | 1 + O(max width) work list | O(max width) |

`total_size` sums into a `std::size_t`; `std::accumulate(..., int{0})` over `size()` values is how
a flatten of a large container ends up under-allocated and then out of bounds.

The deep case does not change the asymptotics, only the failure mode: both walks are O(n), but one

## What breaks

* **No `reserve`.** The answer is correct, the cost is O(n log n) copies and up to 2× the final
  memory, and nothing anywhere reports it — the only symptom is a slow flatten. This is the bug the
  item exists for, and the test measures it instead of asserting it by eye.
* **`reserve` with the wrong total.** Summing `size()` into an `int`, or reserving the *outer*
  count (`nested.size()`) instead of the element count, leaves the vector regrowing anyway — the
  reserve looks deliberate and buys nothing.
* **`resize` instead of `reserve`.** Now every element is default-constructed and then assigned
  over, and `T` must be default-constructible: two silent regressions for the same typo.
* **`std::views::join` on a temporary.** `auto v = make_nested() | std::views::join;` leaves `v`
  pointing at a destroyed vector. ASan reports a use-after-free at the read, several lines away
  from the join, and the code looks correct at the point of the bug.
* **Calling `size()` on the joined view.** `join_view` is not a `sized_range`; `std::ranges::size(v)`
  does not compile. Replacing it with `std::ranges::distance` is O(n) — the "lazy" version is not
  cheaper to measure than the eager one, it is only cheaper to *create*.
* **Recursing without a depth bound.** `flatten_recursive` on a chain-shaped tree aborts with a
  stack overflow (SIGSEGV, `DEADLYSIGNAL` under ASan) at a depth the data can easily contain —
  2·10^4 levels here — and the same is true of any recursive helper it calls, including a
  recursive `leaf_count` used to reserve.
* **The destructor recurses too.** `~Nested` destroys its `children`, so a 50 000-level chain costs
  50 000 destructor frames — and the *closing brace of the test* is where it crashes: with
  `-O0 -g` it overflows, with `-O1 -fsanitize=address` the frames are small enough to survive, so
  the same code aborts or passes depending on the build. The test therefore peels the chain apart
  level by level (`destroy_without_recursion`) instead of letting the scope end do it. Any tree
  deep enough to need an iterative walk needs an iterative teardown as well, or it dies on `delete`
  rather than on the traversal.
* **Pushing children in declaration order onto a stack.** Valid, terminating, and produces the
  mirrored sibling order. Nothing errors; the output is just wrong for every tree with siblings.
* **Aliasing: flattening a vector into itself.** `out.insert(out.end(), out.begin(), out.end())`
  is undefined behaviour as soon as the insert reallocates, because `end()` was captured from the
  buffer the insert is about to free. Flattening two *separate* vectors that happen to hold equal
  data is fine; flattening the target into itself is not.
* **Assuming `views::join` flattens more than one level.** `vector<vector<vector<T>>>` needs
  `join` twice (`views::join | views::join`), and the result is still a forward range, not random
  access — the `flatten_*` functions here take exactly two levels for that reason.

## Drills

* [`D14`](../../README.md#d14--cache-false-sharing-branches) — build an AoS `vector<Record>` and
a SoA `vector<int>` layout for the same 1M values, iterate both, and measure. Then re-run the
same loop through a `views::join` over 64-row chunks and explain why the flatten is a *layout*
decision, not just a convenience one (this is the argument `std::flat_map`/`flat_set` formalise
for sorted containers). * [`S04`](../../README.md#s04--container-choice-lab) — measure
`flatten_reserved` vs `flatten_push_back` for 10, 1 000 and 1 000 000 elements and plot
copies/allocations against n; the crossover where "don't bother reserving" stops being true is
much earlier than most people guess. * Take the `Tracked` type from `main.cpp` and add
`noexcept` to its move constructor; re-run the naive flatten and explain the changed copy/move
ratio in one sentence. * Replace `views::join` with a hand-written iterator pair (item 016) and
compare: the view is shorter, the iterators are more predictable in a debugger.

## Provenance

No seed snippet existed for this one — the ladder reserved the number as `action = "new"`.
Ladder: `015`, tier T1, drills `D14`, `S04`.
Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).

of them has a constant ceiling on n that has nothing to do with the data.
