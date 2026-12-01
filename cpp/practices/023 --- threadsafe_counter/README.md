# 023 · Thread-safe counter: mutex vs atomic

One counter, four implementations, one identical correctness test. The interesting part is not which
one is faster — that depends on the machine — but which one is *allowed* to be what it is, and the
one pattern where `memory_order_relaxed` is a bug rather than a tuning knob.

## Problem

Count increments from four threads, 25 000 each, and get exactly 100 000 every single run. Then:

- show that `std::mutex`, `std::atomic::fetch_add(relaxed)` and a CAS retry loop all produce that
  same number, so the lock is a cost with no correctness benefit *for this operation*;
- show what padding changes, in bytes rather than in nanoseconds;
- and show the case where the atomic still needs ordering: publishing a payload behind a flag.

## Interface

```cpp
namespace ladder {

inline constexpr std::size_t cache_line = 64;

class MutexCounter {                 // lock_guard + uint64_t
    void add(std::uint64_t n = 1);
    std::uint64_t get() const;
};

class AtomicCounter {                 // fetch_add(relaxed)
    void add(std::uint64_t n = 1) noexcept;
    std::uint64_t get() const noexcept;
};

class CasCounter {                    // compare_exchange_weak retry loop
    void add(std::uint64_t n = 1) noexcept;
    std::uint64_t get() const noexcept;
};

template <std::size_t Alignment>
struct alignas(Alignment) AlignedCounter { std::atomic<std::uint64_t> value; };

template <std::size_t Alignment>
struct PairOfCounters { AlignedCounter<Alignment> first, second; };

class PublishedValue {                // release store, acquire load
    void publish(std::uint64_t payload) noexcept;
    std::optional<std::uint64_t> read() const noexcept;
    void reset() noexcept;
};

template <class Counter>
std::uint64_t hammer(Counter& counter, unsigned threads, unsigned per_thread);

}  // namespace ladder
```

## Why this design

1. **The lock protects an invariant; this class has none.** `MutexCounter` is correct and would be
   correct with `++value_` from ten threads. But `add()` mutates one `uint64_t` and nothing else, so
   there is no multi-field state to keep consistent — which is exactly the definition of "an atomic
   is enough".
2. **`fetch_add` is the operation, not a loop.** `AtomicCounter::add` is one instruction on x86-64
   (`lock xadd`) and one `ldaxr`/`stlxr` pair on AArch64. Writing the CAS loop by hand
   (`CasCounter`) gets the same total more slowly, which is why the loop is here for *shape*: it is
   the form you must write for an operation the standard library does not provide.
3. **The CAS loop retries with the value the failed exchange wrote back.** `compare_exchange_weak`
   stores the observed value into `expected` on failure, so the next iteration computes
   `observed + n` without a second load. Reloading by hand looks identical and doubles the memory
   traffic; caching `expected` across iterations turns the loop into a livelock on contention.
4. **`relaxed` is chosen deliberately and documented.** No other variable is read or written under
   the same lock, so no happens-before edge is needed between the increment and anything else; the
   only requirement is that no update is lost, which is atomicity, not ordering.
5. **`PublishedValue` is the counter-example, in the same file.** Two atomics, payload and flag.
   `publish` writes the payload with `relaxed` and *then* the flag with `release`; `read` does an
   `acquire` load of the flag and only then reads the payload. The pair is what forbids the payload
   store being reordered after the flag store — and the payload load being hoisted above the flag
   load. Both `relaxed` would let a reader see `ready == true` with a stale payload.
6. **`reset()` is part of the API, not an afterthought.** It clears the flag *before* the payload, so
   no reader observes a half-reset state; that is the same argument in reverse.
7. **Padding is a template parameter, so it can be counted in bytes.** `AlignedCounter<8>` is 8
   bytes; `AlignedCounter<cache_line>` is 64 and 64-aligned. Two `PairOfCounters<8>` members share a
   line (the test asserts it by dividing addresses by 64); two `PairOfCounters<64>` members cannot.
   Correctness is identical, and the test asserts that too — false sharing is a performance fault,
   not a correctness fault.
8. **64 is written down as `cache_line`, not taken from a library constant.**
   `std::hardware_destructive_interference_size` is the "right" answer and is still missing from
   parts of the ecosystem. A named constant with a comment is honest; a magic 64 in five places
   is not.
9. **`std::atomic_ref` avoids making the field atomic.** When a struct must stay trivial and
   standard-layout (shared with C, memcpy'd, or in a POD array), `atomic_ref` gives atomic access
   without changing the type — demonstrated on a plain two-word struct.
10. **`is_always_lock_free` is asserted at run time.** A `static_assert` here would turn a 32-bit
    build into a compile error deep inside a template; a failed `check` says which claim broke.

## Complexity

| operation | cost |
|---|---|
| `MutexCounter::add` | uncontended: two atomic RMWs; contended: a futex sleep |
| `AtomicCounter::add` | one locked RMW, no branch, no syscall |
| `CasCounter::add` | one load plus at least one CAS; retries under contention, so unbounded worst case |
| `PublishedValue::publish` | two stores, one of them a store-release (`dmb ish` on AArch64, free on x86) |
| padded vs unpadded | +56 bytes per counter, minus the line ping-pong between cores |

Nothing above is a throughput number; the only measured quantities in this item are totals and
`sizesof`.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `value_++` on a plain `uint64_t` | totals come out short and differ between runs (lost updates) | `test_atomic_counter_is_exact_under_contention` asserts the exact total an atomic must reach |
| `expected` not refreshed in the CAS loop | a livelock, or a total stuck at a stale value | `test_cas_counter_is_exact_under_contention` |
| `relaxed` on the *flag* in `publish` | a reader sees `ready == true` with payload `0` — routine on AArch64, rare on x86-64 | `test_release_acquire_publishes_the_payload` pins the contract; only TSan can prove the absence of the race |
| `reset()` clearing the payload first | a reader observes the old payload with the flag still up | `test_release_acquire_publishes_the_payload`, second half |
| Two unpadded counters in one struct | correct totals, two cores ping-ponging one cache line | `test_adjacent_counters_share_a_line_unless_padded` asserts the shared line mechanically |
| A mutex for a pure counter | correct, and a futex under contention | `test_mutex_counter_is_exact_under_contention` (same total, more work) |
| Assuming 8-byte atomics are lock-free | on 32-bit targets they are not, and `add` becomes a library call | `test_lock_free_is_reported_not_assumed` |

Run the suite under ThreadSanitizer to check the ordering claims rather than trusting them:

```
cmake -S cpp -B /tmp/build023tsan -DCMAKE_BUILD_TYPE=Debug \
      -DCMAKE_CXX_FLAGS=-fsanitize=thread -DCMAKE_EXE_LINKER_FLAGS=-fsanitize=thread
cmake --build /tmp/build023tsan --target threadsafe_counter
ctest --test-dir /tmp/build023tsan -R threadsafe_counter --output-on-failure
```

## Drills

**D14 · Concurrency primitives.** The requirement "count from N threads and get N×M exactly" is the
drill's acceptance case, asserted for the mutex, the atomic and the CAS loop. The drill's break is
`relaxed`-everywhere: `PublishedValue` is the payload/flag pair where that is wrong, and the test
pins the acquire/release contract.

**X08 · Thread testing.** Every test joins before it asserts, and every assertion is an exact count or
a `sizeof` — nothing sleeps, nothing measures elapsed time, nothing depends on how many cores the box
has. `hammer` is the shared harness, so the three counters are exercised by literally the same code
path.

## Provenance

The manifest row points at `refreshers/31_advanced_concurrency.cpp` for reading. The four counter
shapes are the standard ones; written for this item are the shared `hammer` harness, the
`address / 64` definition of "shares a cache line" used as an assertion, and `PublishedValue` with
its `reset()` ordering.
