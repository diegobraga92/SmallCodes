# 011 — Fixed-size memory pool allocator

**Time:** 50 min · **Topics:** allocators, alignment, intrusive free list, ownership

## Problem

Implement `ladder::PoolAllocator`, a fixed-size-block allocator backed by one
preallocated buffer.

- `PoolAllocator(block_size, capacity)` allocates one aligned region and threads
  every block onto an intrusive free list (the block itself stores the `next`
  pointer).
- `allocate()` returns a block or `nullptr` when exhausted; `deallocate(ptr)`
  pushes it back in O(1) and must accept `nullptr`.
- Blocks must be aligned for any type, and `block_size` must be rounded up to
  the alignment boundary.
- Track `in_use()`, `available()`, `capacity()`; the destructor asserts every
  block was returned.
- No per-block calls to `new`/`delete` after construction.

## Follow-ups

- Why is an intrusive list better than a side `std::vector<void*>`?
- What changes if blocks need over-alignment (e.g. `alignas(64)`)?
- How would you add arenas or per-thread pools to remove contention?

## Deliverable

Implement `PoolAllocator` in `main.cpp` (the complete self-checking reference is in `solution/main.cpp`), then:

```sh
cd "cpp/practices/011 --- memory_pool_allocator"
cmake -S . -B build && cmake --build build -j
# reference implementation and checks:
cd solution && cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/memory_pool_allocator
```

## Reference

The root is the starter (`main.cpp`); the complete self-checking reference lives
in `solution/`. Attempt the drill before opening it.
