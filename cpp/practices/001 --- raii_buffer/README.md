# 001 — RAII buffer with move semantics

**Time:** 55 min · **Topics:** raii, rule-of-five, move-semantics, copy-elision

## Problem

Implement two owning heap buffers in `namespace ladder`:

1. `Buffer`: a move-only owning array of `int`. It must follow the rule of five
   (destructor, deleted copy, noexcept move constructor and move assignment),
   zero-initialise its elements, and track live instances in `live_count()`.
   Moving must transfer ownership and leave the source empty but usable.
2. `TrackedBuffer`: an owning array that counts copy and move operations, with
   `make_buffer` and `pass_through` helpers to observe guaranteed copy elision.

## Constraints

- No `std::vector`, `std::unique_ptr`, or other owning standard containers.
- Move operations must be `noexcept`; a moved-from object must be safe to
  destroy and its `size()` must be zero.
- Copy assignment should use copy-and-swap (or an equivalently strong guarantee).

## Examples

```cpp
ladder::Buffer source(3);
source[0] = 7;
ladder::Buffer moved(std::move(source));  // moved.size() == 3, source.size() == 0
```

```cpp
ladder::TrackedBuffer::reset_counters();
auto buffer = ladder::make_buffer(8);  // copies == 0, moves == 0 (copy elision)
```

## Follow-ups

- Why must move constructors be `noexcept` for `std::vector` to move elements?
- What happens if `TrackedBuffer` copy assignment allocates and throws?
- How would you add a custom deleter or an allocator template parameter?

## Deliverable

Implement `raii_buffer.cpp` against `raii_buffer.hpp`; `tests.cpp` is the
contract. Then run:

```sh
cd "cpp/practices/001 --- raii_buffer"
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
```

## Reference

The full reference implementation, demo and its build live in `solution/`; the
root keeps the contract header and `tests.cpp`. Attempt your own implementation
before opening `solution/`.

## Reference

The full reference implementation, demo and its build live in `solution/`; the
root keeps the contract header and `tests.cpp`. Implement `raii_buffer.cpp` here
before looking at `solution/`.
