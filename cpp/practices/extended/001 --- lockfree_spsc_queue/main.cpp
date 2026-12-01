/// @file
/// A bounded wait-free SPSC ring buffer: one producer thread, one consumer thread, no mutex.
///
/// `examples/Performance/spsc_ring_buffer.cpp` gets the ordering right and three other things wrong,
/// which is exactly what makes it a good seed. Each of those is addressed here, and each is the reason
/// this class looks the way it does.
///
/// * **Monotonic indices, masked on access — so all `Capacity` slots are usable.** The seed advances
///   `next(i) = (i + 1) & mask` and detects "full" as `next_tail == head`, which is the classic ring
///   trick that can only ever hold `Capacity - 1` items and makes `size()` ambiguous. Keeping the
///   counters monotonic and masking only when indexing removes the ambiguity: usable capacity is
///   exactly `Capacity`, and `tail - head` *is* the size.
/// * **Raw storage plus placement new — empty slots hold no `T`.** The seed declares `T buffer_[Capacity]`,
///   which forces `T` to be default-constructible and value-initialises every slot up front. Here the
///   buffer is `alignas(T)` bytes: a slot is constructed when the producer writes it and destroyed when
///   the consumer takes it, so `std::unique_ptr`, `std::string`, and any move-only type work, and a
///   partially filled queue owns exactly the objects it contains.
/// * **The destructor destroys what is still queued.** Without that loop every item left in the ring
///   leaks its payload — a bug that never shows up in the throughput test and always shows up in ASan.
/// * **Two separate cache lines, without hand-rolled padding.** The seed pads with
///   `char pad_[CACHE_LINE_SIZE - sizeof(atomic<size_t>)]`, which silently breaks the day the atomic
///   grows. `alignas(kCacheLine)` on each index says what is meant: the producer's store must not
///   invalidate the line the consumer is reading.
/// * **Relaxed for our own index, acquire/release for the other one.** The producer only ever *stores*
///   the tail and only ever *loads* the head, so its tail accesses need no ordering against anything it
///   did not write; the release store publishes the element write, and the consumer's acquire load is
///   what makes it visible. Skipping the release on the tail is a data race on the element that TSan
///   reports only under load.
/// * **No blocking, no spinning, no backoff — the caller chooses.** A lock-free queue that spins inside
///   `push` hides a scheduler decision inside a container. `try_push`/`try_pop` are wait-free and tell
///   you `false`; whether that becomes a `yield()`, a `nanosleep`, or a dropped sample belongs to the
///   caller who knows the latency budget.
/// * **SPSC is a contract, not a runtime check.** Two producers would interleave two `relaxed` loads and
///   one `release` store into a lost element or a double-write. Enforcing that with an atomic flag would
///   put a contended RMW on the fast path; instead the constraint is stated once, in the type's name.

#include <atomic>
#include <chrono>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <new>
#include <optional>
#include <string_view>
#include <thread>
#include <type_traits>
#include <utility>

namespace ladder {

/// 64 is the destructive-interference size on every mainstream target. `std::hardware_destructive_
/// interference_size` exists since C++17, but GCC warns under `-Winterference-size` whenever it is used
/// in a constant that ends up in a class layout, so the count is pinned here and the assumption named.
inline constexpr std::size_t kCacheLine = 64;

template <class T, std::size_t Capacity>
class SpscQueue {
    static_assert(Capacity > 0, "a queue needs at least one slot");
    static_assert((Capacity & (Capacity - 1)) == 0, "Capacity must be a power of two, for the mask");

public:
    SpscQueue() = default;
    ~SpscQueue() { destroy_live_elements(); }

    // Two threads, two roles. Copying or moving the queue would give a second producer for free.
    SpscQueue(const SpscQueue&) = delete;
    SpscQueue& operator=(const SpscQueue&) = delete;
    SpscQueue(SpscQueue&&) = delete;
    SpscQueue& operator=(SpscQueue&&) = delete;

    static constexpr std::size_t capacity() noexcept { return Capacity; }

    /// Producer side. Returns false when the ring is full; never blocks.
    bool try_push(const T& value) { return try_emplace(value); }
    bool try_push(T&& value) { return try_emplace(std::move(value)); }

    /// Producer side, in-place: no temporary, no move, no `T` needed before the slot exists.
    template <class... Args>
    bool try_emplace(Args&&... args) {
        const std::size_t tail = tail_.load(std::memory_order_relaxed);
        // Acquire: read the consumer's progress *and* see the slots it has released.
        if (tail - head_.load(std::memory_order_acquire) == Capacity) return false;

        ::new (static_cast<void*>(raw_slot(tail & kMask))) T(std::forward<Args>(args)...);

        // Release: everything above (the element write) happens before the slot becomes visible.
        tail_.store(tail + 1, std::memory_order_release);
        return true;
    }

    /// Consumer side. Moves the front element into `out` and destroys the ring's copy.
    bool try_pop(T& out) {
        const std::size_t head = head_.load(std::memory_order_relaxed);
        // Acquire pairs with the producer's release store: if we see the new tail, we see the element.
        if (head == tail_.load(std::memory_order_acquire)) return false;

        T* slot = live_slot(head & kMask);
        out = std::move(*slot);
        slot->~T();
        // Release: the producer may reuse this slot as soon as it sees the new head.
        head_.store(head + 1, std::memory_order_release);
        return true;
    }

    /// Consumer side, no pre-existing `T`. Same guarantees as `try_pop(T&)`.
    std::optional<T> try_pop() {
        const std::size_t head = head_.load(std::memory_order_relaxed);
        if (head == tail_.load(std::memory_order_acquire)) return std::nullopt;

        T* slot = live_slot(head & kMask);
        std::optional<T> out{std::in_place, std::move(*slot)};
        slot->~T();
        head_.store(head + 1, std::memory_order_release);
        return out;
    }

    /// Exact when called from one side with the other side quiet; otherwise a snapshot that may be
    /// stale by the time it is returned. Reads the other side's counter *once*.
    std::size_t size() const noexcept {
        const std::size_t head = head_.load(std::memory_order_acquire);
        const std::size_t tail = tail_.load(std::memory_order_acquire);
        return tail - head;
    }

    bool empty() const noexcept { return size() == 0; }
    bool full() const noexcept { return size() == Capacity; }

private:
    static constexpr std::size_t kMask = Capacity - 1;

    void* raw_slot(std::size_t index) noexcept {
        return static_cast<void*>(storage_ + index * sizeof(T));
    }

    /// `launder` tells the optimiser the pointer refers to the object placement-new created there.
    T* live_slot(std::size_t index) noexcept {
        return std::launder(reinterpret_cast<T*>(raw_slot(index)));
    }

    void destroy_live_elements() noexcept {
        const std::size_t head = head_.load(std::memory_order_relaxed);
        const std::size_t tail = tail_.load(std::memory_order_relaxed);
        for (std::size_t index = head; index != tail; ++index) {
            live_slot(index & kMask)->~T();
        }
    }

    // Own index and the other side's index, on separate cache lines, in separate sections: the
    // producer's store must not bounce the line the consumer is spinning on.
    alignas(kCacheLine) std::atomic<std::size_t> head_{0};  // consumer's read cursor
    alignas(kCacheLine) std::atomic<std::size_t> tail_{0};  // producer's write cursor

    // Uninitialised storage: a slot holds a `T` only while it is queued.
    alignas(kCacheLine) alignas(T) unsigned char storage_[Capacity * sizeof(T)];
};

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::SpscQueue;
using ladder::kCacheLine;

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

/// Counts constructions and destructions, so a leaked or double-destroyed slot is visible as a number.
struct Tracked {
    static std::atomic<int> live;
    static std::atomic<int> made;
    static std::atomic<int> unmade;

    explicit Tracked(int value) : value(value) {
        ++live;
        ++made;
    }
    Tracked(const Tracked& other) : value(other.value) {
        ++live;
        ++made;
    }
    Tracked(Tracked&& other) noexcept : value(other.value) {
        other.value = -1;
        ++live;
        ++made;
    }
    Tracked& operator=(Tracked&& other) noexcept {
        value = other.value;
        other.value = -1;
        return *this;  // assignment creates nothing, so it counts nothing
    }
    Tracked& operator=(const Tracked& other) {
        value = other.value;
        return *this;
    }
    ~Tracked() {
        --live;
        ++unmade;
    }

    int value;
};

std::atomic<int> Tracked::live{0};
std::atomic<int> Tracked::made{0};
std::atomic<int> Tracked::unmade{0};

void test_empty_queue_refuses_to_pop() {
    SpscQueue<int, 4> queue;

    int out = 0;
    check(!queue.try_pop(out), "try_pop on an empty queue returns false");
    check(!queue.try_pop().has_value(), "the optional overload returns nullopt");
    check(queue.empty(), "and the queue reports itself empty");
    check(!queue.full(), "but not full");
    check_eq(queue.size(), std::size_t{0}, "size() is zero");
    check_eq(queue.capacity(), std::size_t{4}, "capacity is the template argument");
}

void test_pushes_and_pops_in_fifo_order() {
    SpscQueue<int, 8> queue;
    check(queue.try_push(1), "push 1");
    check(queue.try_push(2), "push 2");
    check(queue.try_push(3), "push 3");
    check_eq(queue.size(), std::size_t{3}, "three items queued");

    int out = 0;
    check(queue.try_pop(out), "pop");
    check_eq(out, 1, "first in, first out");
    check(queue.try_pop(out), "pop");
    check_eq(out, 2, "then the second");
    const std::optional<int> third = queue.try_pop();
    check(third.has_value(), "then the third");
    check_eq(third.value_or(-1), 3, "with the value that was pushed");
    check(queue.empty(), "and the queue is empty again");
}

void test_all_capacity_slots_are_usable() {
    SpscQueue<int, 4> queue;

    for (int value = 0; value < 4; ++value) {
        check(queue.try_push(value), "every one of the Capacity slots accepts a push");
    }
    check(queue.full(), "the queue reports full");
    check_eq(queue.size(), std::size_t{4}, "and holds Capacity items, not Capacity - 1");
    check(!queue.try_push(99), "one more push is refused");

    int out = 0;
    check(queue.try_pop(out), "pop one");
    check_eq(out, 0, "the front");
    check(queue.try_push(42), "which frees exactly one slot");
    check_eq(queue.size(), std::size_t{4}, "back to full");

    check(queue.try_pop(out), "drain: 1");
    check_eq(out, 1, "second item");
    check(queue.try_pop(out), "drain: 2");
    check_eq(out, 2, "third item");
    check(queue.try_pop(out), "drain: 3");
    check_eq(out, 3, "fourth item");
    check(queue.try_pop(out), "drain: 42");
    check_eq(out, 42, "the item pushed after the pop");
}

void test_wraparound_keeps_order() {
    SpscQueue<int, 4> queue;
    int next_push = 0;
    bool in_order = true;

    // Push three, pop three, eleven times: the ring wraps many times over the same four slots.
    for (int round = 0; round < 11; ++round) {
        for (int i = 0; i < 3; ++i) {
            if (!queue.try_push(next_push++)) in_order = false;
        }
        for (int i = 0; i < 3; ++i) {
            int out = -1;
            if (!queue.try_pop(out)) {
                in_order = false;
                continue;
            }
            if (out != next_push - 3 + i) in_order = false;
        }
    }
    check(in_order, "33 items survived 11 wraps of a 4-slot ring, in order");
    check(queue.empty(), "and the queue drains to empty");
}

void test_move_only_payload() {
    SpscQueue<std::unique_ptr<int>, 4> queue;

    check(queue.try_push(std::make_unique<int>(7)), "a move-only payload can be pushed");
    std::optional<std::unique_ptr<int>> taken = queue.try_pop();  // value_or would copy: no
    check(taken.has_value(), "and comes back out");
    check(taken && *taken != nullptr, "owning the pointer the producer allocated");
    check_eq(taken && *taken ? **taken : -1, 7, "with its value intact");
    check(queue.empty(), "and the slot is gone");
}

void test_emplace_constructs_in_place() {
    struct NoDefault {
        NoDefault(int a, int b) : sum(a + b) {}
        int sum;
    };
    SpscQueue<NoDefault, 2> queue;

    check(queue.try_emplace(2, 3), "try_emplace builds the slot from arguments");
    std::optional<NoDefault> out = queue.try_pop();
    check(out.has_value(), "and it pops");
    check_eq(out ? out->sum : -1, 5, "constructed in place, no temporary and no default ctor");
}

void test_live_elements_are_destroyed() {
    Tracked::live = 0;
    Tracked::made = 0;
    Tracked::unmade = 0;
    {
        SpscQueue<Tracked, 8> queue;
        check(queue.try_emplace(1), "queue a tracked element");
        check(queue.try_emplace(2), "queue another");
        check_eq(Tracked::live.load(), 2, "two objects are alive inside the ring");

        Tracked out(0);
        check(queue.try_pop(out), "pop one");
        check_eq(out.value, 1, "the first one");
        check_eq(Tracked::live.load(), 2, "the queue destroyed its copy, the caller owns one");
    }  // the queue still holds one element here
    check_eq(Tracked::live.load(), 0, "the destructor destroyed the element still in the ring");
    check_eq(Tracked::made.load(), Tracked::unmade.load(), "every construction was matched");
}

void test_single_producer_transfers_every_item() {
    constexpr int kItems = 200000;

    SpscQueue<std::uint64_t, 256> queue;
    std::atomic<bool> producer_done{false};
    std::atomic<int> consumed{0};
    std::atomic<std::uint64_t> sum{0};

    std::thread producer([&queue, &producer_done] {
        for (int i = 0; i < kItems; ++i) {
            const std::uint64_t value = static_cast<std::uint64_t>(i);
            while (!queue.try_push(value)) std::this_thread::yield();  // the caller owns the policy
        }
        producer_done.store(true, std::memory_order_release);
    });

    std::thread consumer([&queue, &producer_done, &consumed, &sum] {
        std::uint64_t value = 0;
        while (true) {
            if (queue.try_pop(value)) {
                sum.fetch_add(value, std::memory_order_relaxed);
                consumed.fetch_add(1, std::memory_order_relaxed);
                continue;
            }
            if (producer_done.load(std::memory_order_acquire) && queue.empty()) break;
            std::this_thread::yield();
        }
    });

    producer.join();
    consumer.join();

    check_eq(consumed.load(), kItems, "every item crossed the ring exactly once");
    const std::uint64_t expected = static_cast<std::uint64_t>(kItems - 1) * kItems / 2;
    check_eq(sum.load(), expected, "and the sum proves none was lost, duplicated or reordered");
    check(queue.empty(), "the ring is empty at the end");
}

void test_order_is_preserved_across_threads() {
    constexpr int kItems = 50000;

    SpscQueue<int, 64> queue;
    std::atomic<bool> producer_done{false};
    std::atomic<int> out_of_order{0};
    std::atomic<int> consumed{0};

    std::thread producer([&queue, &producer_done] {
        for (int i = 0; i < kItems; ++i) {
            while (!queue.try_push(i)) std::this_thread::yield();
        }
        producer_done.store(true, std::memory_order_release);
    });

    std::thread consumer([&queue, &producer_done, &out_of_order, &consumed] {
        int expected = 0;
        int value = 0;
        while (true) {
            if (queue.try_pop(value)) {
                if (value != expected) out_of_order.fetch_add(1, std::memory_order_relaxed);
                ++expected;
                consumed.fetch_add(1, std::memory_order_relaxed);
                continue;
            }
            if (producer_done.load(std::memory_order_acquire) && queue.empty()) break;
            std::this_thread::yield();
        }
    });

    producer.join();
    consumer.join();

    check_eq(consumed.load(), kItems, "50000 sequence numbers received");
    check_eq(out_of_order.load(), 0, "zero of them out of order: FIFO across the thread boundary");
}

void test_shape_and_traits() {
    static_assert(!std::is_copy_constructible_v<SpscQueue<int, 4>>, "a queue has one producer");
    static_assert(!std::is_move_constructible_v<SpscQueue<int, 4>>, "and one consumer");
    check(alignof(SpscQueue<int, 4>) >= kCacheLine, "the indices are cache-line separated from each other");
    check(!std::is_trivially_destructible_v<SpscQueue<Tracked, 4>>,
          "the ring must destroy what it still holds");
}

int run_tests() {
    test_empty_queue_refuses_to_pop();
    test_pushes_and_pops_in_fifo_order();
    test_all_capacity_slots_are_usable();
    test_wraparound_keeps_order();
    test_move_only_payload();
    test_emplace_constructs_in_place();
    test_live_elements_are_destroyed();
    test_single_producer_transfers_every_item();
    test_order_is_preserved_across_threads();
    test_shape_and_traits();
    return failures == 0 ? 0 : 1;
}

void demo() {
    std::printf("lockfree_spsc_queue: one producer, one consumer, no mutex\n");
    std::printf("  sizeof(SpscQueue<int, 1024>) = %zu bytes, alignof = %zu\n",
                sizeof(SpscQueue<int, 1024>), alignof(SpscQueue<int, 1024>));

    struct Sample {
        std::uint64_t seq;
        std::uint64_t stamp_ns;
    };

    constexpr int kSamples = 1000000;
    SpscQueue<Sample, 1024> queue;
    std::atomic<bool> done{false};
    std::atomic<std::uint64_t> received{0};
    std::atomic<std::uint64_t> checksum{0};
    std::atomic<std::uint64_t> empty_polls{0};

    const auto start = std::chrono::steady_clock::now();

    std::thread producer([&queue, &done, start] {
        for (int i = 0; i < kSamples; ++i) {
            const std::uint64_t stamp = static_cast<std::uint64_t>(
                std::chrono::duration_cast<std::chrono::nanoseconds>(
                    std::chrono::steady_clock::now() - start)
                    .count());
            Sample sample{static_cast<std::uint64_t>(i), stamp};
            while (!queue.try_push(sample)) std::this_thread::yield();
        }
        done.store(true, std::memory_order_release);
    });

    std::thread consumer([&queue, &done, &received, &checksum, &empty_polls] {
        Sample sample{};
        while (true) {
            if (queue.try_pop(sample)) {
                checksum.fetch_add(sample.seq, std::memory_order_relaxed);
                received.fetch_add(1, std::memory_order_relaxed);
                continue;
            }
            if (done.load(std::memory_order_acquire) && queue.empty()) break;
            empty_polls.fetch_add(1, std::memory_order_relaxed);  // the caller's backoff, visible
            std::this_thread::yield();
        }
    });

    producer.join();
    consumer.join();

    const auto elapsed = std::chrono::duration_cast<std::chrono::milliseconds>(
        std::chrono::steady_clock::now() - start);
    const std::uint64_t expected = static_cast<std::uint64_t>(kSamples - 1) * kSamples / 2;

    std::printf("  %d samples, %llu received, %llu empty polls, %lld ms\n", kSamples,
                static_cast<unsigned long long>(received.load()),
                static_cast<unsigned long long>(empty_polls.load()),
                static_cast<long long>(elapsed.count()));
    std::printf("  checksum %s (expected %llu)\n",
                checksum.load() == expected ? "matches" : "MISMATCH",
                static_cast<unsigned long long>(expected));
    std::printf("  note: the empty polls are the *consumer's* choice to yield, not the queue's\n");
}

}  // namespace

int main(int argc, char** argv) {
    if (argc > 1 && std::string_view(argv[1]) == "--selftest") {
        const int rc = run_tests();
        if (rc == 0) std::printf("all lockfree_spsc_queue tests passed\n");
        return rc;
    }
    if (argc > 1 && std::string_view(argv[1]) == "--help") {
        std::printf("usage: %s [--selftest|--help]\n", argv[0]);
        return 0;
    }
    demo();
    return 0;
}
