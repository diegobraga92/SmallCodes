# 010 — Ring buffer with wraparound

## Problem

A queue of fixed capacity, allocated once, that never shifts elements on push or pop: a write
index and a read index that both wrap. The honest difficulty is not the modulo — it is that a
wrapped buffer's contents are **not contiguous**, and that "full" and "empty" look identical if
you only track the two indices.

## Interface

```cpp
template <class T, std::size_t N>
class RingBuffer {
    bool push(const T&);                  // false + no change when full
    bool force_push(T);                   // overwrites the oldest when full; true if it dropped
    std::optional<T> pop();               // nullopt when empty

    T& operator[](std::size_t index);      // 0 = oldest
    T& front(); T& back();

    std::size_t size() const noexcept;
    static constexpr std::size_t capacity() noexcept;
    bool empty() const noexcept;
    bool full() const noexcept;
    std::size_t dropped() const noexcept;  // force_push losses since the last clear()
    void clear() noexcept;

    std::span<T> first_span();             // the two physical runs, oldest first
    std::span<T> second_span();
    std::size_t copy_to(std::span<T> out) const;  // linearise; returns elements copied
};
```

## Why this design

**`std::array<T, N>`, so every slot exists from construction.** Pushes assign into a slot and
pops only advance `head_`; nothing is ever constructed, destroyed or allocated. The cost is
visible in the type system: `T` must be default-constructible and assignable, and you pay for
`N` constructed objects even when the buffer is empty. A ring buffer is a *fixed* structure —
if the size is not known up front, item 007's growable container is the right tool.

**`size_` is stored, not derived.** `head_ == tail_` is both full and empty; the classic bug is
inferring fullness from index equality and then either reporting a full buffer as empty or
overwriting live data. Keeping a size makes both states unambiguous, and `full()`/`empty()` are
one comparison each.

**The wrap is `% N`, and that is the whole arithmetic lesson.** `(head_ + size_) % N` for the
write position, `(head_ + 1) % N` after a pop, `(head_ + index) % N` for logical indexing.
Sizing at a power of two lets the compiler turn `%` into `&`, which is why real-time buffers are
2^k — but nothing here requires it, and `N == 3` is tested to prove it.

**`force_push` overwrites in place and advances `head_`.** When full, the slot at `head_` holds
the oldest element; overwriting it with the newest and moving `head_` forward keeps the logical
order correct with no shifting. That single line is why `dropped()` exists: a lossy buffer must
say how much it lost.

**`push`/`force_push` are both provided because the policies are not interchangeable.** Reject
(lossless, bounded) and overwrite-oldest (lossy, always accepts) have different return types so
the caller cannot confuse "queued" with "replaced something".

**Contiguity is exposed as two runs, not pretended away.** `first_span()`/`second_span()` give
the address-ordered runs; `copy_to()` linearises when one contiguous buffer is needed. Anything
that reads `slots()` and assumes logical order is wrong exactly when the buffer is wrapped —
which is the state the wrap tests construct on purpose.

## Complexity

| operation | time | notes |
|---|---|---|
| `push` / `force_push` | O(1) | one assignment, one index update |
| `pop` | O(1) | no shifting, no destruction |
| `operator[]` | O(1) | one modulo |
| `first_span` / `second_span` | O(1) | no copying |
| `copy_to(n)` | O(min(size, n)) | the only operation that copies |
| `clear` | O(1) | resets two indices; slots stay constructed |

Space is exactly `N * sizeof(T)` plus two indices, allocated at construction and never again —

## What breaks

* **Assuming the contents are contiguous.** `std::span(slots().data(), size())` compiles and
  walks wrapped elements in the wrong order; `test_spans_expose_the_two_runs` builds exactly
  that wrapped state and asserts the two-run concatenation instead.
* **`force_push` that shifts elements.** Correct output, and O(n) per push: an insertion into
  the middle of a queue, which is the one thing a ring buffer must never do.
* **Deriving size from the indices.** After `N` pushes the buffer is full but `head_ == tail_`,
  so `empty()` reports true and the next push overwrites a live element — silently, with no
  failing assertion unless the test checks size and order together.
* **`force_push` returning "dropped" unconditionally.** The first version of
  `test_force_push_drops_the_oldest` asserted three drops after `force_push 5,6,7`, but the
  `pop()` between 5 and 6 made room, so the counter read 2. The buffer was right; the expected
  value ignored an operation. The test now pins that case explicitly: a `force_push` that fits
  drops nothing.
* **`copy_to` with a short destination.** Copying `size()` elements into a smaller span overruns
  it (ASan: heap-buffer-overflow); the contract is a *prefix*, and the test checks the prefix is
  the oldest elements rather than an arbitrary subset.
* **`clear()` that also reset `dropped()`.** Harmless-looking, and it hides loss: a monitoring
  loop that clears the buffer would report a clean slate while elements were being dropped.

## Drills

* [`S04`](../../README.md#s04--container-choice-lab) — reimplement the buffer with two indices
only (`head_`, `tail_`) and a single "one slot empty" convention; decide what capacity you now
really have and why. * Make `N` a power of two and check with `-O2 -S` that the modulo became a
mask; then explain what happens to that optimisation when `N` is a runtime value. * Add a
`try_push_bulk(std::span<const T>)` that uses the two runs directly, and measure how many
assignments it avoids versus `push` in a loop.

## Provenance

Sources: `examples/circ_buffer.cpp`, `examples/Performance/circ_buf_thread_safe.cpp`.
Ladder: `010`, tier T1, drills `S04`.
Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).

that is the property the item exists for.
