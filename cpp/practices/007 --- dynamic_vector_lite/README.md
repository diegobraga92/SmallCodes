# 007 — `std::vector`-like dynamic array

## Problem

Grow a contiguous array in place with amortised O(1) `push_back`, without ever constructing an
element nobody asked for, without losing the strong exception guarantee when a relocation
throws, and without reading a moved-from element when the argument aliases the buffer. The
interesting part is not the pointer; it is what growth does to objects that already exist.

## Interface

```cpp
template <class T>
class VectorLite {
    VectorLite() noexcept;                        // no allocation
    explicit VectorLite(std::size_t count);       // value-initialised
    ~VectorLite();
    VectorLite(const VectorLite&);                // deep copy
    VectorLite& operator=(const VectorLite&);     // copy-and-swap
    VectorLite(VectorLite&&) noexcept;            // steals, empties the source
    VectorLite& operator=(VectorLite&&) noexcept;

    void push_back(const T&);                     // aliasing-safe
    void push_back(T&&);
    template <class... Args> T& emplace_back(Args&&...);
    void pop_back() noexcept;
    void reserve(std::size_t);                    // never shrinks
    void clear() noexcept;                        // destroys, keeps the buffer
    void swap(VectorLite&) noexcept;

    T& operator[](std::size_t) noexcept;          // unchecked
    T& at(std::size_t);                           // throws std::out_of_range
    T& front(); T& back(); T* data();
    std::size_t size() const noexcept;
    std::size_t capacity() const noexcept;
    bool empty() const noexcept;
    T* begin(); T* end();                         // contiguous pointers

    static int allocations() noexcept;            // growth counter
    static int relocations() noexcept;
};
```

## Why this design

**Raw storage, not `new T[n]`.** `capacity()` may exceed `size()`, and the slots in between
must contain *nothing* — no constructed objects. The buffer comes from
`std::allocator<T>::allocate` and elements are created with `std::construct_at`, spelled out
one at a time so a throwing constructor leaves a consistent `size_`.

**Doubling, because the arithmetic is the whole point.** Growing by one on each push costs
`O(n)` per push and `O(n²)` to fill an array; doubling costs `O(1)` amortised and exactly
`log2(n)+1` allocations. The test pushes 1000 elements and asserts `capacity() == 1024` and
`allocations() == 11` — a number no linear-growth implementation can produce.

**`relocate` moves only when the move is `noexcept`.** If a move could throw halfway through
relocation, the old buffer would be partially moved-from and unrecoverable: the strong
guarantee would be impossible. So the choice is
`if constexpr (is_nothrow_move_constructible_v<T>)` move else copy — precisely what
`std::vector` does, and the reason `noexcept` on your move constructor is not decoration.

**The `catch (...)` block in `allocate_and_relocate` is the strong guarantee.** The relocated
prefix is destroyed, the new buffer released, and the exception rethrown while
`buffer_`/`size_`/`capacity_` still describe the original, untouched elements. The test drives
this with a `Fragile` type that throws from its third copy and then checks size, capacity and
element values are all unchanged — and that the vector still works afterwards.

**`push_back(v[0])` copies the argument first.** If growth is about to relocate the element the
argument refers to, the reference dangles *during* the relocation. Detecting the overlap with a
byte-range check and copying to a local first is cheap (only when growth happens) and turns a
use-after-relocation into a plain copy.

**Copy assignment is copy-and-swap.** Not for self-assignment (the `if (this != &other)` check
handles that) but for exception safety: a throwing copy leaves the target exactly as it was.

## Complexity

| operation | time | notes |
|---|---|---|
| `push_back` / `emplace_back` | O(1) amortised, O(n) worst | reallocation relocates `n` elements |
| `push_back` with aliasing argument | O(1) amortised | one extra copy of the argument |
| `operator[]`, `at`, `front`, `back` | O(1) | `at` adds one comparison |
| `reserve(n)` | O(n) | only when `n > capacity()` |
| `clear` | O(n) | destroys, no deallocation |
| `pop_back` | O(1) | destroys one element |
| copy / move construction | O(n) / O(1) | the move is three pointer swaps |


## What breaks

* **A throwing relocation + failed growth.** Relocation *copies* here (`Fragile`'s move is not
  `noexcept`), the third copy throws, and the half-built buffer is destroyed. Skip the `catch`
  and the vector is left owning freed storage — ASan reports heap-use-after-free on the next
  access, which is how this failure first showed up.
* **`new T[n]` instead of allocator storage.** With `Tracked`, `VectorLite(count)` would report
  `Tracked::live == 2*count` (one set of default-constructed temporaries, one set copied), and a
  throwing constructor would leak the whole block.
* **Growing by `capacity() + 1`.** `allocations()` becomes 1000 for 1000 pushes and the test
  fails on both counters; the `capacity - size < size` check fails too.
* **`push_back(values.front())` without the alias check.** `values[0]` is moved-from before it
  is copied, so the appended element is garbage; the test pins both `values[0]` and `values[4]`.
* **Self-assignment without the guard** (if the assignment is written by hand rather than
  copy-and-swap): `release()` frees the buffer, then the copy reads from freed memory.
* **`clear()` that also deallocates.** The reuse test finds a new buffer address and a fresh
  allocation; nothing crashes, but "clear keeps the capacity" is part of the contract.

## Drills

* [`S12`](../../README.md#s12--strong-exception-guarantee) — grow the container, then delete the
`try`/`catch` and run the failing-growth test under ASan to watch the double-free it prevents. *
[`D01`](../../README.md#d01--vector-lite) — implement `insert(iterator, const T&)` and
`erase(iterator)`; the aliasing rule now applies to an interior position, and `erase` must not
throw. * Make the growth factor a policy parameter and measure relocations for 1.5x versus 2x.

## Provenance

Source: `examples/generic_container.cpp`. Ladder: `007`, tier T1, drills `D01`, `S12`.
Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).

Space is `capacity() * sizeof(T)` — at most `2 * size() * sizeof(T)` because growth doubles.
