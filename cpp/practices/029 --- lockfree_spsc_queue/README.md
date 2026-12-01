# 029 · Lock-free SPSC queue

A bounded ring buffer with one producer and one consumer, no mutex and no spinning: two atomic
cursors, a `release` store that publishes the element, an `acquire` load that observes it, and raw
slot storage so that only queued elements exist.

## Problem

- `SpscQueue<T, Capacity>` holds exactly `Capacity` items (`Capacity` a power of two); `try_push`
  returns `false` when full and `try_pop` returns `false` when empty. Neither ever blocks.
- `try_emplace(args...)` constructs the slot in place, so move-only and non-default-constructible types
  work and no temporary is created.
- Ordering is FIFO, including across wrap-around and across the thread boundary.
- A slot is constructed when it is written and destroyed when it is read; the destructor destroys
  whatever is still queued.
- The two cursors live on separate cache lines so the producer's store does not invalidate the line the
  consumer is reading.
- `size()`, `empty()`, `full()` are snapshots for diagnostics, not synchronisation.
- One producer thread, one consumer thread — a contract stated in the type, not a runtime check.

## Interface

```cpp
template <class T, std::size_t Capacity>          // Capacity: power of two
class SpscQueue {
public:
    SpscQueue();                                  // non-copyable, non-movable
    ~SpscQueue();                                 // destroys what is still queued

    static constexpr std::size_t capacity() noexcept;

    bool try_push(const T& value);                // producer
    bool try_push(T&& value);
    template <class... Args> bool try_emplace(Args&&... args);

    bool try_pop(T& out);                         // consumer: moves out, destroys the slot
    std::optional<T> try_pop();

    std::size_t size() const noexcept;             // snapshot, not synchronisation
    bool empty() const noexcept;
    bool full() const noexcept;
};
```

## Why this design

1. **Monotonic indices, masked only when indexing — so all `Capacity` slots are usable.**
   `examples/Performance/spsc_ring_buffer.cpp` advances `next(i) = (i + 1) & mask` and treats
   `next_tail == head` as full. That is the classic ring trick, and it costs a slot: the queue can only
   ever hold `Capacity - 1` items, and "full" and "empty" are one element apart. Keeping `head`/`tail`
   monotonic removes the ambiguity — `tail - head` *is* the size, `full` is `size == Capacity`, and
   `test_all_capacity_slots_are_usable` asserts the difference.
2. **`alignas(T)` bytes instead of `T buffer_[Capacity]`.** The seed's array requires `T` to be
   default-constructible and value-initialises every slot on construction — for `Capacity = 1024` that
   is 1024 default-constructed objects that exist only to be assigned over. Placement new into raw
   storage means an empty slot holds no `T` at all, which is what makes `unique_ptr` and any
   non-default-constructible type work (`test_emplace_constructs_in_place`).
3. **Every construct is matched by a destruct, including at destruction.** Slots are destroyed in
   `try_pop` and again in the destructor for whatever is still queued; without that second loop,
   a queue still holding `std::string` payloads leaks them. `Tracked`'s `made == unmade` is the check.
4. **`std::launder` on the way back out.** The compiler is entitled to assume storage that was never
   assigned still holds its old value; `launder` tells it a new object lives at that address. It costs
   nothing at run time and it is the difference between "works today" and "works with aggressive
   inlining and `const` members".
5. **`relaxed` for my own cursor, `acquire`/`release` for the other side.** The producer is the only
   writer of `tail_`, so its own load needs no ordering; the `release` store on `tail_` is what makes
   the element write visible, and the consumer's `acquire` load of `tail_` is what consumes that
   ordering. `seq_cst` would also work and would put an `mfence` on both fast paths for nothing. The
   `head_` pair is symmetric, which is why the same code serves both directions.
6. **`alignas(kCacheLine)` on each cursor, not hand-rolled `char pad_[64 - sizeof(atomic)]`.** The
   seed's arithmetic breaks silently when the atomic's size changes or a member is inserted before it;
   the alignment attribute states the intent and lets the compiler place the object. The demo prints
   `alignof` so the claim is visible, and `-Winterference-size` is the reason `kCacheLine` is a local
   named constant rather than `std::hardware_destructive_interference_size`.
7. **Two `try_*` methods and no `push` that spins.** A lock-free container that spins internally has
   made a scheduling decision on the caller's behalf, and the caller is the only one who knows the
   latency budget: `yield()`, a short `nanosleep`, or dropping the sample are all correct in different
   programs. The demo counts its own empty polls to make that ownership visible.
8. **`try_pop(T&)` and `try_pop() -> optional<T>` both exist, deliberately.** The out-parameter form
   reuses the consumer's object and works for types that are move-assignable but not
   move-constructible; the `optional` form works when there is nothing to reuse. `value_or` is avoided
   for move-only payloads precisely because it copies (`test_move_only_payload`).
9. **Not copyable and not movable.** Moving a queue behind a live producer creates a second producer —
   the exact violation the type is named after. Deleting the operations makes that a compile error at
   the call site; a runtime check on an atomic flag would put an RMW on both fast paths.
10. **`size()` reads the cursors with `acquire`.** It is a diagnostic and it is allowed to be stale, but
    it must never be nonsense: `acquire` keeps it from reading a cursor whose element writes are not yet
    visible. Two loads, no lock, no claim that the pair is atomic — the doc comment says exactly that.

## Complexity

| operation | cost |
|---|---|
| `try_push` / `try_emplace` | O(1), wait-free: one `acquire` load, one placement new, one `release` store |
| `try_pop` | O(1), wait-free: one `acquire` load, one move, one destroy, one `release` store |
| `size` / `empty` / `full` | two `acquire` loads; a snapshot, exact only when the other side is quiet |
| `capacity` | compile-time constant; `Capacity` usable slots |
| memory | `Capacity * sizeof(T)` + two cache-line-padded cursors; no per-item allocation, ever |
| contention | one cache line per cursor; the two threads never write the same line |

The cost that is deliberately *not* here: no fairness, no backpressure beyond `false`, no multi-consumer
support. An MPMC ring needs a per-slot sequence number (Vyukov's bounded queue) so a slot is never
published before its contents; that is a different item's worth of reasoning, and this one stays
provably correct by having exactly one writer per cursor.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `head == tail` as "empty" together with masked increments | one slot is permanently wasted; a full queue refuses the `Capacity`-th item | `test_all_capacity_slots_are_usable` |
| `relaxed` on the `tail_` store | the consumer occasionally reads a half-written element; TSan sees it only under load | `test_single_producer_transfers_every_item` (sum and count must be exact) |
| `relaxed` on the `head_` store | the producer overwrites a slot the consumer is still reading | the same test, plus `test_order_is_preserved_across_threads` |
| Plain `T buffer_[Capacity]` | `std::unique_ptr` payloads do not compile; every slot is default-constructed up front | `test_move_only_payload`, `test_emplace_constructs_in_place` |
| Forgetting the destructor's destroy loop | live elements leak; `made != unmade`, ASan reports it at exit | `test_live_elements_are_destroyed` |
| Missing `std::launder` | stale values read out of reused storage, usually only with optimisations on | `test_wraparound_keeps_order` (33 items through 4 slots) |
| Adjacent cursors, no padding | false sharing: both cores bounce one line per operation | the demo prints `alignof`; D14 measures the penalty |
| A queue that spins inside `try_push` | a producer pinned on a full ring burns a core, and the caller cannot tune it | not a correctness bug: the API simply has no blocking `push` |
| Two producers (or two consumers) | lost or duplicated elements, non-reproducibly | `static_assert`s plus the documented contract; no runtime check, by design |
| Copying or moving the queue | a second producer for free | `test_shape_and_traits` (`static_assert` on the traits) |

## Drills

**D14 · Cache, false sharing, branches.** The drill's measurement half maps directly onto this type:
`alignas(kCacheLine)` on the two cursors *is* the drill's padded-counter experiment, and deleting one of
the two `alignas` specifiers is the drill's break step — a 1M-item transfer slows down measurably with
no change in logic. The demo is shaped as a small measurement harness (throughput, elapsed ms, empty
polls) rather than a benchmark suite, because the number that matters is the *difference* between padded
and unpadded, not an absolute figure.

**X08 · Concurrency hardening.** This is the wait-free end of the spectrum the drill walks: the
condition-variable protocol of `14_threads.cpp` is replaced by two atomics and a memory-ordering
argument, and the break step becomes "drop one `release` and watch the sum stop matching". TSan is the
tool that finds a missing ordering here — and it cannot see the false-sharing cost at all — while the
exact sum-and-count assertions in the two threaded tests are what turn a lost element into a failing
test instead of a mystery.

## Provenance

Seeded from `examples/Performance/spsc_ring_buffer.cpp` (the ring, the cache-line padding, the
`yield()`-on-full producer) and `examples/Performance/lockfree_cas.cpp` (the `compare_exchange_weak`
retry loop, which is deliberately *not* used here: SPSC needs no RMW at all, and its absence is the
point). Written for this item: monotonic cursors with masked indexing so every slot is usable,
`alignas(T)` slot storage with placement new and `launder`, the destructor's destroy-live-elements pass,
`try_emplace`, the `optional` overload for move-only payloads, and the two threaded tests (200k-item sum,
50k-item order) that pin the memory-ordering argument.
