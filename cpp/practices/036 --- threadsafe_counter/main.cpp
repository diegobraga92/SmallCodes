/// @file
/// The same counter four ways -- `std::mutex`, a relaxed atomic, a CAS retry loop, and a padded
/// atomic -- plus the one thing a relaxed atomic must not be used for.
///
/// * **A counter has no invariant that spans two fields.** That is the whole reason `fetch_add` is
///   enough: `++value_` under a mutex exists to protect *an invariant*, and "the number went up
///   once" is not one. When there is nothing to protect, the lock is pure overhead -- and the
///   correctness test is identical for all four versions, which is the point.
/// * **The payload is the total, never the speed.** Every test here asserts an exact number
///   (`threads × per_thread`) after joining, so a lost update fails the test whatever the machine's
///   core count or scheduling. Nothing measures nanoseconds: timing assertions on shared CI boxes
///   are how concurrency tests get deleted.
/// * **`memory_order_relaxed` is correct for the count and wrong for the publication.** A counter
///   needs atomicity, not ordering: no other variable is read or written under the same lock, so no
///   happens-before edge is required. `PublishedValue` is the counter-example -- the payload must be
///   written *before* the flag that advertises it, and that ordering is a `release` store paired
///   with an `acquire` load. Swap either for `relaxed` and a reader may see `ready == true` with a
///   stale payload: on x86 that is rare, on AArch64 it is routine, and it is never legal.
/// * **Padding is a footprint fact, not a benchmark.** `alignas(64)` makes two counters land in
///   different cache lines; the test asserts `sizeof(aligned) == 64`, `sizeof(unpadded) == 8` and
///   that the two unpadded values share `address / 64`. Whether the padding *helps* on your box is a
///   measurement, and this item does not pretend to make it.
/// * **A CAS loop must retry with the value the failed exchange handed back.**
///   `compare_exchange_weak` rewrites `expected` on failure; ignoring that and reloading by hand is
///   how a loop turns into a spin that recomputes the same wrong number.
/// * **`std::atomic_ref` means the field does not have to become atomic.** `Plain{a, b}` stays a
///   plain aggregate and one member is counted through a reference -- useful when the struct is
///   shared with code that must keep it trivial.
/// * **Lock-free is a runtime property here, not an assumption.** `is_always_lock_free` is checked
///   in a test rather than `static_assert`ed, so a 32-bit build reports the fact instead of failing
///   to compile for a reason nobody reads.

#include <atomic>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <mutex>
#include <optional>
#include <string_view>
#include <thread>
#include <utility>
#include <vector>

namespace ladder {

/// The line size is written down once. It is 64 on every x86-64 and on most AArch64 cores; using
/// `std::hardware_destructive_interference_size` would be more portable in theory and is not
/// implemented by every standard library in practice.
inline constexpr std::size_t cache_line = 64;

// ---------------------------------------------------------------------------
// 1. A lock: correct, and the only one of the four that can do more than count.
// ---------------------------------------------------------------------------
class MutexCounter {
public:
    void add(std::uint64_t n = 1) {
        const std::lock_guard<std::mutex> lock(mutex_);
        value_ += n;
    }

    [[nodiscard]] std::uint64_t get() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return value_;
    }

private:
    mutable std::mutex mutex_;
    std::uint64_t value_ = 0;
};

// ---------------------------------------------------------------------------
// 2. An atomic: the same total, no lock, and no ordering guarantee to lose.
// ---------------------------------------------------------------------------
class AtomicCounter {
public:
    void add(std::uint64_t n = 1) noexcept { value_.fetch_add(n, std::memory_order_relaxed); }

    [[nodiscard]] std::uint64_t get() const noexcept {
        return value_.load(std::memory_order_relaxed);
    }

private:
    std::atomic<std::uint64_t> value_{0};
};

// ---------------------------------------------------------------------------
// 3. A CAS loop: what `fetch_add` does internally, and what you must write yourself for an
//    operation the standard does not provide (a max, a min, a conditional swap).
// ---------------------------------------------------------------------------
class CasCounter {
public:
    void add(std::uint64_t n = 1) noexcept {
        std::uint64_t expected = value_.load(std::memory_order_relaxed);
        while (!value_.compare_exchange_weak(expected, expected + n, std::memory_order_relaxed,
                                             std::memory_order_relaxed)) {
            // `expected` now holds what the failed exchange saw; the loop retries with it.
        }
    }

    [[nodiscard]] std::uint64_t get() const noexcept {
        return value_.load(std::memory_order_relaxed);
    }

private:
    std::atomic<std::uint64_t> value_{0};
};

// ---------------------------------------------------------------------------
// 4. The same atomic, aligned so that no second counter shares its cache line.
// ---------------------------------------------------------------------------
template <std::size_t Alignment>
struct alignas(Alignment) AlignedCounter {
    std::atomic<std::uint64_t> value{0};

    void add(std::uint64_t n = 1) noexcept { value.fetch_add(n, std::memory_order_relaxed); }

    [[nodiscard]] std::uint64_t get() const noexcept {
        return value.load(std::memory_order_relaxed);
    }
};

/// Two counters in one object, with whatever alignment the caller chose: `8` puts them in the same
/// cache line (false sharing), `cache_line` puts them one line apart.
template <std::size_t Alignment>
struct PairOfCounters {
    AlignedCounter<Alignment> first;
    AlignedCounter<Alignment> second;
};

// ---------------------------------------------------------------------------
// 5. The publication pattern: the one place relaxed is a bug.
// ---------------------------------------------------------------------------
class PublishedValue {
public:
    /// The payload is written first, deliberately with `relaxed`: it needs no ordering of its own.
    /// The *flag* is what carries the ordering, via `release`.
    void publish(std::uint64_t payload) noexcept {
        payload_.store(payload, std::memory_order_relaxed);
        ready_.store(true, std::memory_order_release);
    }

    /// `acquire` pairs with the `release` above: seeing `ready == true` means the payload store is
    /// visible. Reading the payload with `relaxed` afterwards is then safe.
    [[nodiscard]] std::optional<std::uint64_t> read() const noexcept {
        if (!ready_.load(std::memory_order_acquire)) return std::nullopt;
        return payload_.load(std::memory_order_relaxed);
    }

    void reset() noexcept {
        ready_.store(false, std::memory_order_relaxed);
        payload_.store(0, std::memory_order_relaxed);
    }

private:
    std::atomic<bool> ready_{false};
    std::atomic<std::uint64_t> payload_{0};
};

// ---------------------------------------------------------------------------
// The harness: identical for all four, which is the argument.
// ---------------------------------------------------------------------------
template <class Counter>
[[nodiscard]] std::uint64_t hammer(Counter& counter, unsigned threads, unsigned per_thread) {
    std::vector<std::thread> workers;
    workers.reserve(threads);
    for (unsigned t = 0; t < threads; ++t) {
        workers.emplace_back([&counter, per_thread] {
            for (unsigned i = 0; i < per_thread; ++i) counter.add();
        });
    }
    for (std::thread& worker : workers) worker.join();
    return counter.get();
}

/// Two counters, two threads, one counter each: the shape false sharing is about.
template <class Pair>
void hammer_pair(Pair& pair, unsigned per_thread) {
    std::thread first([&pair, per_thread] {
        for (unsigned i = 0; i < per_thread; ++i) pair.first.add();
    });
    std::thread second([&pair, per_thread] {
        for (unsigned i = 0; i < per_thread; ++i) pair.second.add();
    });
    first.join();
    second.join();
}

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::AlignedCounter;
using ladder::AtomicCounter;
using ladder::CasCounter;
using ladder::cache_line;
using ladder::hammer;
using ladder::hammer_pair;
using ladder::MutexCounter;
using ladder::PairOfCounters;
using ladder::PublishedValue;

int failures = 0;

void check(bool ok, std::string_view what) {
    if (!ok) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

template <class A, class B>
void check_eq(const A& actual, const B& expected, std::string_view what) {
    if (!(actual == expected)) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

/// Which cache line an object starts in, as an integer: two equal values mean two objects share a
/// line, which is the mechanical definition of false sharing.
[[nodiscard]] std::uintptr_t line_of(const void* address) noexcept {
    return reinterpret_cast<std::uintptr_t>(address) / cache_line;
}

constexpr unsigned kThreads = 4;
constexpr unsigned kPerThread = 25000;
constexpr std::uint64_t kExpected = std::uint64_t{kThreads} * kPerThread;

void test_mutex_counter_is_exact_under_contention() {
    MutexCounter counter;
    check_eq(hammer(counter, kThreads, kPerThread), kExpected, "a mutex loses no increments");
}

void test_atomic_counter_is_exact_under_contention() {
    AtomicCounter counter;
    check_eq(hammer(counter, kThreads, kPerThread), kExpected,
             "a relaxed atomic loses no increments");
    counter.add(4);
    check_eq(counter.get(), kExpected + 4, "and it takes a batch as easily as one increment");
}

void test_cas_counter_is_exact_under_contention() {
    CasCounter counter;
    check_eq(hammer(counter, kThreads, kPerThread), kExpected,
             "the CAS loop converges on the total");
    counter.add(0);
    check_eq(counter.get(), kExpected, "a zero increment is a no-op");
}

void test_padding_changes_the_footprint() {
    check_eq(sizeof(AlignedCounter<8>), std::size_t{8}, "unpadded: one word");
    check_eq(sizeof(AlignedCounter<cache_line>), cache_line, "padded: one whole cache line");
    check_eq(alignof(AlignedCounter<cache_line>), cache_line, "and it starts on a line boundary");
    check(sizeof(MutexCounter) >= sizeof(std::uint64_t), "the mutex version is bigger");
}

void test_adjacent_counters_share_a_line_unless_padded() {
    alignas(cache_line) PairOfCounters<8> adjacent;
    alignas(cache_line) PairOfCounters<cache_line> separated;

    check_eq(line_of(&adjacent.first.value), line_of(&adjacent.second.value),
             "two 8-byte counters land in the same cache line");

    const bool distinct = line_of(&separated.first.value) != line_of(&separated.second.value);
    check(distinct, "two 64-byte counters land one line apart");
    check_eq(sizeof(PairOfCounters<cache_line>), 2 * cache_line, "at the price of 128 bytes");

    hammer_pair(adjacent, 1000);
    hammer_pair(separated, 1000);
    check_eq(adjacent.first.get(), std::uint64_t{1000},
             "sharing a line costs nothing in correctness");
    check_eq(separated.second.get(), std::uint64_t{1000}, "and neither does separating them");
}

void test_release_acquire_publishes_the_payload() {
    PublishedValue value;
    check(!value.read().has_value(), "nothing is visible before the flag is set");

    std::thread writer([&value] { value.publish(42); });
    writer.join();

    check_eq(value.read().value_or(0), std::uint64_t{42},
             "after the release store the payload is seen");
    value.reset();
    check(!value.read().has_value(), "reset takes the flag down first");
}

void test_atomic_ref_counts_into_a_plain_struct() {
    struct Plain {
        std::uint64_t first = 0;
        std::uint64_t second = 0;
    };

    Plain plain;
    const std::atomic_ref<std::uint64_t> ref{plain.first};
    ref.fetch_add(3, std::memory_order_relaxed);

    check_eq(plain.first, std::uint64_t{3}, "the plain field was counted through the reference");
    check_eq(plain.second, std::uint64_t{0}, "and the other field was left alone");
    check_eq(sizeof(Plain), std::size_t{16}, "the struct is still two words");
}

void test_lock_free_is_reported_not_assumed() {
    check(std::atomic<std::uint64_t>::is_always_lock_free,
          "8-byte atomics must be lock-free for the claims in this item to hold");
    check(std::atomic<bool>::is_always_lock_free, "and so must the publication flag");
}

int run_tests() {
    test_mutex_counter_is_exact_under_contention();
    test_atomic_counter_is_exact_under_contention();
    test_cas_counter_is_exact_under_contention();
    test_padding_changes_the_footprint();
    test_adjacent_counters_share_a_line_unless_padded();
    test_release_acquire_publishes_the_payload();
    test_atomic_ref_counts_into_a_plain_struct();
    test_lock_free_is_reported_not_assumed();
    return failures == 0 ? 0 : 1;
}

void demo() {
    std::printf("-- %u threads x %u increments --\n", kThreads, kPerThread);

    MutexCounter mutex_counter;
    AtomicCounter atomic_counter;
    CasCounter cas_counter;
    const std::uint64_t by_mutex = hammer(mutex_counter, kThreads, kPerThread);
    const std::uint64_t by_atomic = hammer(atomic_counter, kThreads, kPerThread);
    const std::uint64_t by_cas = hammer(cas_counter, kThreads, kPerThread);

    std::printf("  mutex         : %llu\n", static_cast<unsigned long long>(by_mutex));
    std::printf("  atomic relaxed: %llu\n", static_cast<unsigned long long>(by_atomic));
    std::printf("  cas loop      : %llu\n", static_cast<unsigned long long>(by_cas));
    std::printf("  expected      : %llu\n", static_cast<unsigned long long>(kExpected));

    std::printf("\n-- footprint --\n");
    std::printf("  AlignedCounter<8>  : size %2zu align %2zu\n", sizeof(AlignedCounter<8>),
                alignof(AlignedCounter<8>));
    std::printf("  AlignedCounter<64> : size %2zu align %2zu\n",
                sizeof(AlignedCounter<cache_line>), alignof(AlignedCounter<cache_line>));

    alignas(cache_line) PairOfCounters<8> adjacent;
    alignas(cache_line) PairOfCounters<cache_line> separated;
    std::printf("  pair, unpadded     : line %zu and line %zu\n", line_of(&adjacent.first.value),
                line_of(&adjacent.second.value));
    std::printf("  pair, padded       : line %zu and line %zu\n", line_of(&separated.first.value),
                line_of(&separated.second.value));

    std::printf("\n-- publication --\n");
    PublishedValue published;
    std::printf("  before publish: %s\n", published.read().has_value() ? "visible" : "nothing");
    std::thread writer([&published] { published.publish(42); });
    writer.join();
    std::printf("  after  publish: %llu\n",
                static_cast<unsigned long long>(published.read().value_or(0)));
}

}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run_tests();
    if (selftest) {
        std::printf("%s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
        return status;
    }
    demo();
    std::printf("\nstatus: %s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
    return status;
}
