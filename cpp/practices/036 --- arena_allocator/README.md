# 036 · Arena / pool allocator

Two allocators that give up `free` in exchange for speed, and the STL adapter that shows exactly what
that trade costs: a bump pointer, a fixed-block pool with an intrusive free list, and a `std::vector` that
consumes 15 slots to hold 5 elements because an arena cannot take memory back.

## Problem

- `Arena(bytes)` hands out memory by moving an offset: `allocate(bytes, alignment)` returns a slot or
  `nullptr`, `create<T>(args...)` placement-news a `T` into one, and there is no per-block `free`.
- Memory comes back exactly two ways: `rewind(mark)` to an earlier mark (the scoped version) or `reset()`
  (everything). `reset()` runs no destructors — the arena owns bytes, not lifetimes.
- `allocate` honours the requested alignment by rounding the **address**, so an `alignas(64)` type lands on
  a 64-byte boundary even after a 1-byte allocation. A non-power-of-two alignment throws.
- Overflow returns `nullptr` and leaves the offset untouched; it never wraps and never grows.
- `Pool(block_size, block_count)` gives O(1) `allocate()`/`deallocate()` with the free-list link stored in
  the free block itself, so there is no metadata. Exhaustion is `nullptr` — a pool that grew in place
  would move every live block.
- `ArenaAllocator<T>` adapts the arena to the standard allocator protocol. `deallocate` is a no-op, which
  is the honest cost of the adapter rather than a hidden one.

## Interface

```cpp
class Arena {
public:
    explicit Arena(std::size_t bytes);
    [[nodiscard]] std::byte* allocate(std::size_t bytes,
                                      std::size_t alignment = alignof(std::max_align_t));
    template <class T, class... Args> [[nodiscard]] T* create(Args&&... args);  // nullptr when full
    [[nodiscard]] std::size_t mark() const noexcept;
    void rewind(std::size_t mark);                     // throws on a mark in the future
    void reset() noexcept;                             // frees everything, runs no destructor
    [[nodiscard]] std::size_t used() const noexcept;
    [[nodiscard]] std::size_t capacity() const noexcept;
    [[nodiscard]] std::size_t remaining() const noexcept;
};

class Pool {
public:
    Pool(std::size_t block_size, std::size_t block_count);
    [[nodiscard]] std::byte* allocate() noexcept;      // nullptr when exhausted
    void deallocate(std::byte* block) noexcept;        // O(1), LIFO reuse
    [[nodiscard]] std::size_t block_size() const noexcept;
    [[nodiscard]] std::size_t in_use() const noexcept;
    [[nodiscard]] std::size_t block_count() const noexcept;
};

template <class T>
class ArenaAllocator {
public:
    using value_type = T;
    explicit ArenaAllocator(Arena* arena) noexcept;
    template <class U> ArenaAllocator(const ArenaAllocator<U>&) noexcept;
    [[nodiscard]] T* allocate(std::size_t count);      // throws std::bad_alloc when the arena is full
    void deallocate(T*, std::size_t) noexcept;         // a no-op: the arena cannot reclaim
    template <class U> [[nodiscard]] bool operator==(const ArenaAllocator<U>&) const noexcept;
};
```

## Why this design

1. **Alignment rounds the address, not the size.** `(current + alignment - 1) & ~(alignment - 1)` is the
   whole trick, and it is the difference between "works for every type in this file" and "works for every
   type". A size-rounding allocator is right until an over-aligned type arrives, and then it is undefined
   behaviour that no ordinary test notices — which is why the test allocates one byte first and then a
   `alignas(64)` object.
2. **The overflow check is ordered for overflow.** `padding + bytes > capacity - offset` compares two
   small numbers; `offset + padding + bytes > capacity` can wrap and pass. Same arithmetic, one is a
   correct allocator and the other is a heap smash at 4 GB of arena.
3. **A refused allocation does not move the offset.** The alternative — recording the padding and failing
   later — turns "out of memory" into "out of memory, and the arena is now poisoned", which is
   unrecoverable and untestable.
4. **`mark`/`rewind` is a stack, `reset` is the wholesale version.** A parser that allocates per token and
   unwinds per production needs the former; a per-request arena needs the latter. `rewind` validates that
   the mark is in the past, because a corrupted mark silently produces overlapping allocations, and the
   symptom of that is a wrong answer rather than a crash.
5. **`reset()` not running destructors is the design, not an oversight.** It is what makes reset O(1). The
   cost is that an arena cannot hold anything owning a resource (`std::string`, `std::vector`, a file
   handle) unless the caller destroys it first. The `Tracked::alive` counter is the measurement: two live
   objects before `reset()`, two after.
6. **The pool's free list lives in the free blocks.** One `void*` per block, zero external metadata, and
   O(1) for both operations. The price is a single block size per pool, which is exactly right for "many
   fixed-size nodes" (a connection pool, a message pool) and exactly wrong for anything else.
7. **Exhaustion is `nullptr`, not growth.** A pool is a fixed reservation; growing it means a new buffer,
   which means every pointer already handed out dangles. Returning `nullptr` gives the caller the chance
   to fall back to the general heap, which is a decision it can make and the pool cannot.
8. **The adapter documents its own waste.** `deallocate` cannot do anything, so `std::vector` behind an
   arena pays for every reallocation it would normally discard: 1, 2, 4, 8 slots for five elements — 15 in
   total, 60 bytes of a 1024-byte arena for 20 bytes of payload. `reserve()` matters ten times more here,
   and this paragraph is where the next reader finds that out instead of production.

## Complexity

| operation | `Arena` | `Pool` |
|---|---|---|
| allocate | O(1): one add, one mask, one compare | O(1): pop the free list |
| free one block | not supported — by design | O(1): push the free list |
| free everything | `reset()` O(1), no destructors | not supported, by design |
| memory per block | 0 bytes of metadata, padding to alignment | 8 bytes (the link) inside each free block |
| fragmentation | none within the arena; the region is lost when it is abandoned | none: every block is the same size |

The numbers from the demo: 24-byte blocks with 8-byte alignment land 24 bytes apart, because the buffer
base is already 8-aligned; `rewind(mark)` returns 96 bytes to the free list in O(1), which is the entire
reason to use an arena for a request-scoped parse.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Rounding the size instead of the address | an `alignas(64)` object sits on an 8-byte boundary; every access is UB | `test_over_aligned_allocation_lands_on_its_boundary` (address `% 64 == 0`) |
| `offset + bytes > capacity` | the comparison wraps and a full arena hands out a slot past the end | `test_overflow_returns_nullptr_and_does_not_move_the_offset` |
| Advancing the offset on a failed allocation | the arena is poisoned by a request that was refused | same test: `used()` is unchanged |
| A `rewind` that trusts its argument | overlapping allocations, and a wrong answer instead of a crash | `test_rewind_rejects_a_mark_in_the_future` |
| Expecting `reset()` to run destructors | every arena-owned `std::string` leaks its heap buffer | `test_reset_returns_the_buffer_without_running_destructors` (`alive == 2` after reset) |
| A pool that grows | every pointer already handed out dangles | `test_pool_reuses_a_freed_block_and_reports_exhaustion` (the fourth block is `nullptr`) |
| A pool without a free list | exhaustion after one pass, and `deallocate` doing nothing | same test: the freed block is returned by the next `allocate()` |
| `std::vector` behind the adapter without `reserve` | three times the memory of the live elements, invisible until the arena runs out | `test_a_vector_in_an_arena_grows_by_doubling_and_never_reclaims` (15 slots for 5) |

## Drills

**P02 · Allocation and fragmentation.** The drill asks where allocations come from and what they cost; this
item answers with the two shapes an allocator takes when the general heap is the wrong answer. Exercise:
delete the alignment argument from `Arena::allocate`, add `alignas(64)` to `Aligned64`, and watch
`-fsanitize=address` stay quiet while `-fsanitize=alignment` reports the misaligned access — the lesson
being that a sanitizer only finds what it was asked to look for. Then instrument `Pool` with a counter for
"blocks handed out after a free" and confirm the LIFO reuse the test asserts.

Also worth doing with `allocator_arena.cpp` and `allocator_pool.cpp` open beside this file: they are the
seeds, and the differences are the item — the seed bumps without alignment, and its "free list" is a
`std::vector<std::byte*>` on the heap, which is metadata the pool here does not need.

## Provenance

Seeded from `examples/Performance/allocator_arena.cpp` and `examples/Performance/allocator_pool.cpp`, both
of which implement the idea but neither of which survives the over-alignment test or can be exhausted
cleanly: the arena rounds sizes instead of addresses, and the pool keeps its free list in a heap-allocated
`std::vector`. Written for this item: the address-aligned bump allocator, the offset arithmetic ordered
against overflow, `mark`/`rewind`, the intrusive free list, the `ArenaAllocator` adapter, and the nine
tests — including the two that measure what the arena costs (`Tracked::alive` and the vector's doubling).

Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).
