# 001 — Move semantics and the Rule of Five

## Problem

One class owns a heap buffer, so the compiler's defaults are all wrong: the implicit copy
copies the pointer (double free), and declaring a destructor suppresses the implicit move.
Write all five special members by hand and prove, with a live-allocation counter, that none of
the four combinations leaks, double-frees, or silently degrades to a copy.

## Interface

```cpp
class Buffer {
    explicit Buffer(std::size_t size);            // zero-initialised
    ~Buffer();
    Buffer(const Buffer&);                        // deep copy
    Buffer& operator=(const Buffer&);             // copy-and-swap
    Buffer(Buffer&&) noexcept;                    // steals, empties the source
    Buffer& operator=(Buffer&&) noexcept;
    void swap(Buffer&) noexcept;
    [[nodiscard]] std::size_t size() const;  int* data() const;
    int& operator[](std::size_t);            [[nodiscard]] bool empty() const;
    static int live_allocations();                // leak / double-free detector
    static int moves();                           // proves relocation used moves
};
```

## Why this design

1. **All five members, not zero.** The alternative — hold a `std::vector<int>` and write no
   special members — is what production code should do, and is exactly what this item cannot
   do: the exercise is the machinery the standard library already has. `static_assert`s pin
   the contract (`nothrow_move_constructible`, `copy_constructible`).
2. **`noexcept` on both moves is load-bearing.** `std::vector` relocates elements only when
   the move cannot throw; otherwise it copies them to keep the strong guarantee. The test
   `test_vector_growth_moves_because_the_move_is_noexcept` counts move constructions during
   `emplace_back` growth — without `noexcept` it fails, which is how the rule is *observed*
   rather than memorised.
3. **Copy assignment by copy-and-swap.** Constructing the copy first gives the strong
   exception guarantee (a failed `new` leaves `*this` untouched) and makes self-assignment
   correct with no branch. Move assignment *does* need the `this != &other` guard, because it
   releases before it steals.
4. **A moved-from object is empty, not "valid but unspecified".** `data_ == nullptr`,
   `size_ == 0`, and `release()` tolerates a null pointer — so destroying or reassigning a
   moved-from buffer is trivially safe, and the tests can assert it.

## Complexity

| | |
|---|---|
| construction / copy | O(n) time, O(n) space |
| move construction / assignment | O(1), no allocation |
| destruction | O(1) |

## What breaks

- **A move without `noexcept` silently becomes a copy inside every standard container** — no
  warning, just O(n) per growth step instead of O(1).
- **`live_allocations()` counts buffers, not objects.** After a move, two objects exist but
  only one allocation does; an assertion expecting one per object fails (it did, first run).
- **Copy-and-swap allocates twice** on assignment (the temporary plus the swap). The
  alternative — reuse an existing buffer when capacities match — trades that for a `capacity_`
  member and an aliasing analysis this box does not need.

## Drills

[`S08`](../../README.md#s08--rule-of-five-audit),
[`W10`](../../README.md#w10--newdelete-discipline) in [§5](../../README.md#5-theory-drills).

## Provenance

From `refreshers/09_move_and_copyelision.cpp`: the original had a move constructor *without*
`noexcept` and no copy assignment at all (only a copy constructor), and no tests. Now six
tests, five `static_assert`s, and an allocation counter checked by every test.
