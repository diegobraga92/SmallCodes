/// @file
/// A bounded blocking queue: the queue two of this repo's seeds get *almost* right, and the three
/// things it takes to make "almost" into "cannot hang and cannot lose an item".
///
/// * **Bounded needs a second condition variable.** `examples/thread_queue.cpp` and
///   `examples/Performance/queue_thread_safe.cpp` both wake one waiter on `push` and none on `pop`,
///   because neither has a `capacity_`: a queue that can always grow never has a producer to wake.
///   The moment a bound exists, `pop` must notify `not_full_`, or a blocked producer stays blocked
///   forever while space is available.
/// * **The predicate, not the notification, is the contract.** Every wait is
///   `cv.wait(lock, predicate)` and every predicate includes `closed_`. A `condition_variable` may
///   wake spuriously and may miss a notification that arrived between unlocking and waiting; the
///   predicate plus the mutex is what makes both cases harmless.
/// * **`close()` means "no new items", not "discard the old ones".** `pop()` keeps returning items
///   after a close and only then returns `std::nullopt`. The alternative -- dropping the tail on
///   shutdown -- is a data-loss bug that looks like a tidy shutdown.
/// * **Close must wake *both* sides.** `not_empty_.notify_all()` releases consumers waiting for
///   data; `not_full_.notify_all()` releases producers waiting for room. Waking one side is the
///   classic shutdown hang: the process ends with a producer asleep in `push`.
/// * **Notify after unlocking, not while holding.** A notified thread immediately blocks on the
///   mutex we still hold, so it is woken only to be put back to sleep; and with `notify_one` the
///   thread that wakes may not be the one that can make progress.
/// * **`push_for` exists because blocking forever is not always acceptable.** A producer that must
///   not stall an I/O thread uses a timed wait and gets `false` on timeout -- and the same `false`
///   on close, because after a close there is no future in which the push succeeds.
/// * **A zero capacity is rejected, not clamped.** A queue that can never accept an item is a
///   configuration error; silently turning it into capacity 1 hides it until the backpressure
///   analysis is wrong somewhere else.

#include <chrono>
#include <condition_variable>
#include <cstddef>
#include <cstdio>
#include <deque>
#include <mutex>
#include <optional>
#include <stdexcept>
#include <string_view>
#include <thread>
#include <utility>
#include <vector>

namespace ladder {

template <class T>
class BoundedQueue {
public:
    explicit BoundedQueue(std::size_t capacity) : capacity_(capacity) {
        if (capacity == 0) throw std::invalid_argument("BoundedQueue needs a positive capacity");
    }

    BoundedQueue(const BoundedQueue&) = delete;
    BoundedQueue& operator=(const BoundedQueue&) = delete;

    /// Blocks until there is room or the queue is closed. `false` means "closed, item not queued".
    bool push(T value) {
        std::unique_lock<std::mutex> lock(mutex_);
        not_full_.wait(lock, [this] { return closed_ || queue_.size() < capacity_; });
        if (closed_) return false;
        queue_.push_back(std::move(value));
        lock.unlock();
        not_empty_.notify_one();
        return true;
    }

    /// Blocks until an item is available. `nullopt` means "closed *and* drained": the queue always
    /// hands out what it already holds before it reports the end.
    std::optional<T> pop() {
        std::unique_lock<std::mutex> lock(mutex_);
        not_empty_.wait(lock, [this] { return closed_ || !queue_.empty(); });
        if (queue_.empty()) return std::nullopt;
        T value = std::move(queue_.front());
        queue_.pop_front();
        lock.unlock();
        not_full_.notify_one();
        return value;
    }

    /// Never blocks: `false` when full or closed.
    bool try_push(T value) {
        std::unique_lock<std::mutex> lock(mutex_);
        if (closed_ || queue_.size() >= capacity_) return false;
        queue_.push_back(std::move(value));
        lock.unlock();
        not_empty_.notify_one();
        return true;
    }

    /// Never blocks: `nullopt` when empty (or closed and empty).
    std::optional<T> try_pop() {
        std::unique_lock<std::mutex> lock(mutex_);
        if (queue_.empty()) return std::nullopt;
        T value = std::move(queue_.front());
        queue_.pop_front();
        lock.unlock();
        not_full_.notify_one();
        return value;
    }

    /// Waits at most `timeout` for room. `false` on timeout *or* close -- after a close there is no
    /// future in which this item could be accepted.
    template <class Rep, class Period>
    bool push_for(T value, std::chrono::duration<Rep, Period> timeout) {
        std::unique_lock<std::mutex> lock(mutex_);
        const bool room = not_full_.wait_for(lock, timeout, [this] {
            return closed_ || queue_.size() < capacity_;
        });
        if (!room || closed_) return false;
        queue_.push_back(std::move(value));
        lock.unlock();
        not_empty_.notify_one();
        return true;
    }

    /// Idempotent, and safe to call from a shutdown path: no work is done twice.
    void close() {
        {
            const std::lock_guard<std::mutex> lock(mutex_);
            closed_ = true;
        }
        not_empty_.notify_all();
        not_full_.notify_all();
    }

    [[nodiscard]] bool closed() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return closed_;
    }

    [[nodiscard]] std::size_t size() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return queue_.size();
    }

    [[nodiscard]] std::size_t capacity() const noexcept { return capacity_; }

private:
    mutable std::mutex mutex_;
    std::condition_variable not_empty_;
    std::condition_variable not_full_;
    std::deque<T> queue_;
    const std::size_t capacity_;
    bool closed_ = false;
};

/// Pops until the queue reports the end. The shutdown protocol is "`close`, then drain", so it is
/// written once here instead of in every consumer.
template <class T>
[[nodiscard]] std::vector<T> drain(BoundedQueue<T>& queue) {
    std::vector<T> out;
    while (std::optional<T> item = queue.pop()) out.push_back(std::move(*item));
    return out;
}

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::BoundedQueue;
using ladder::drain;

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

void test_fifo_order_and_bookkeeping() {
    BoundedQueue<int> queue(4);
    check_eq(queue.capacity(), std::size_t{4}, "the capacity is what was asked for");
    check_eq(queue.size(), std::size_t{0}, "a fresh queue is empty");

    for (int value = 1; value <= 3; ++value) check(queue.push(value), "room was available");
    check_eq(queue.size(), std::size_t{3}, "three items are held");

    check_eq(queue.pop().value_or(-1), 1, "first in, first out");
    check_eq(queue.pop().value_or(-1), 2, "still first in, first out");
    check_eq(queue.pop().value_or(-1), 3, "and the last one as well");
    check_eq(queue.size(), std::size_t{0}, "the queue is empty again");
}

void test_capacity_is_enforced_without_blocking() {
    BoundedQueue<int> queue(2);
    check(queue.try_push(1), "first item fits");
    check(queue.try_push(2), "second item fits");
    check(!queue.try_push(3), "the third is refused rather than queued");
    check_eq(queue.size(), std::size_t{2}, "and nothing was stored for the refused push");

    check_eq(queue.try_pop().value_or(-1), 1, "try_pop takes the front");
    check(queue.try_push(3), "room reappeared exactly once");
    check_eq(queue.try_pop().value_or(-1), 2, "next in line");
    check_eq(queue.try_pop().value_or(-1), 3, "and the admitted third item");
    check(!queue.try_pop().has_value(), "an empty queue has nothing to hand out");
}

void test_capacity_zero_is_rejected() {
    bool threw = false;
    try {
        const BoundedQueue<int> queue(0);
        (void)queue;
    } catch (const std::invalid_argument&) {
        threw = true;
    }
    check(threw, "a queue of capacity zero is a configuration error, not a clamp");
}

void test_push_blocks_until_a_consumer_makes_room() {
    BoundedQueue<int> queue(2);
    int pushed = 0;
    std::thread producer([&queue, &pushed] {
        for (int value = 0; value < 3; ++value) {
            // The third push must wait here: the queue holds two items and nobody has popped yet.
            if (queue.push(value)) ++pushed;
        }
    });

    check_eq(queue.pop().value_or(-1), 0, "the consumer is served the oldest item");
    producer.join();

    check_eq(pushed, 3, "the blocked push completed once room appeared");
    check_eq(queue.size(), std::size_t{2}, "the two remaining items are still queued");
}

void test_close_wakes_a_waiting_consumer() {
    BoundedQueue<int> queue(2);
    std::optional<int> received = 1;
    std::thread consumer([&queue, &received] { received = queue.pop(); });

    queue.close();
    consumer.join();

    check(!received.has_value(), "a consumer waiting on an empty queue is released by close()");
    check(queue.closed(), "and the queue reports itself closed");
}

void test_close_wakes_a_waiting_producer() {
    BoundedQueue<int> queue(1);
    check(queue.push(1), "the single slot is filled");

    bool accepted = true;
    std::thread producer([&queue, &accepted] { accepted = queue.push(2); });

    queue.close();
    producer.join();

    check(!accepted, "a producer waiting on a full queue is released by close() and refused");
    check_eq(queue.size(), std::size_t{1}, "the item that was already queued stays queued");
}

void test_close_drains_before_reporting_the_end() {
    BoundedQueue<int> queue(4);
    queue.push(1);
    queue.push(2);
    queue.push(3);
    queue.close();

    const std::vector<int> left = drain(queue);
    check_eq(left.size(), std::size_t{3}, "close() does not discard what was already queued");
    check_eq(left[0], 1, "and the drained order is the queue order");
    check_eq(left[2], 3, "all the way to the end");
}

void test_push_after_close_is_refused() {
    BoundedQueue<int> queue(2);
    queue.close();

    check(!queue.push(1), "a blocking push refuses immediately once closed");
    check(!queue.try_push(2), "so does the non-blocking one");
    check_eq(queue.size(), std::size_t{0}, "and neither stored anything");
    queue.close();
    check(queue.closed(), "close() is idempotent");
}

void test_timed_push_gives_up_when_full() {
    using namespace std::chrono_literals;
    BoundedQueue<int> queue(1);
    check(queue.push_for(1, 20ms), "an empty queue accepts a timed push at once");

    check(!queue.push_for(2, 20ms), "a full queue times the push out instead of blocking forever");
    check_eq(queue.size(), std::size_t{1}, "the refused item was not stored");

    check_eq(queue.pop().value_or(-1), 1, "the item that did fit is intact");
    check(queue.push_for(3, 20ms), "and the timeout leaves the queue fully usable");

    queue.close();
    check(!queue.push_for(4, 20ms), "after a close a timed push fails immediately");
}

void test_producers_and_consumers_lose_nothing() {
    constexpr int kProducers = 4;
    constexpr int kConsumers = 3;
    constexpr int kPerProducer = 400;
    constexpr int kTotal = kProducers * kPerProducer;

    BoundedQueue<int> queue(8);
    std::vector<std::vector<int>> streams(kConsumers);

    std::vector<std::thread> consumers;
    consumers.reserve(kConsumers);
    for (int c = 0; c < kConsumers; ++c) {
        consumers.emplace_back([&queue, &streams, c] {
            while (std::optional<int> item = queue.pop()) streams[c].push_back(*item);
        });
    }

    std::vector<std::thread> producers;
    producers.reserve(kProducers);
    for (int p = 0; p < kProducers; ++p) {
        producers.emplace_back([&queue, p] {
            for (int i = 0; i < kPerProducer; ++i) queue.push(p * kPerProducer + i);
        });
    }

    for (std::thread& producer : producers) producer.join();
    queue.close();
    for (std::thread& consumer : consumers) consumer.join();

    std::vector<int> times_seen(kTotal, 0);
    std::size_t delivered = 0;
    bool each_producer_stayed_in_order = true;
    for (const std::vector<int>& stream : streams) {
        delivered += stream.size();
        // FIFO here is a *per-producer* promise, and that is the only one the queue can keep: the
        // four producers run independently, so the global sequence is an interleaving and is not
        // sorted. What must hold is that producer `p`'s items reach any one consumer in the order
        // `p` submitted them -- a subsequence of a FIFO queue inherits the order.
        std::vector<int> last_index(kProducers, -1);
        for (const int item : stream) {
            if (item < 0 || item >= kTotal) continue;
            ++times_seen[item];
            const int producer = item / kPerProducer;
            const int index = item % kPerProducer;
            if (last_index[producer] >= index) each_producer_stayed_in_order = false;
            last_index[producer] = index;
        }
    }

    check_eq(delivered, static_cast<std::size_t>(kTotal), "every item was delivered");

    bool exactly_once = true;
    for (const int seen : times_seen) exactly_once = exactly_once && seen == 1;
    check(exactly_once, "no item was duplicated and none was lost");

    check(each_producer_stayed_in_order,
          "each consumer saw every producer's items in the order that producer submitted them");
}

int run_tests() {
    test_fifo_order_and_bookkeeping();
    test_capacity_is_enforced_without_blocking();
    test_capacity_zero_is_rejected();
    test_push_blocks_until_a_consumer_makes_room();
    test_close_wakes_a_waiting_consumer();
    test_close_wakes_a_waiting_producer();
    test_close_drains_before_reporting_the_end();
    test_push_after_close_is_refused();
    test_timed_push_gives_up_when_full();
    test_producers_and_consumers_lose_nothing();
    return failures == 0 ? 0 : 1;
}

void demo() {
    using namespace std::chrono_literals;

    std::printf("-- capacity 3, three items pushed in a jumbled order --\n");
    BoundedQueue<int> queue(3);
    std::thread producer([&queue] {
        for (const int value : {3, 1, 2}) queue.push(value);
        queue.close();
    });
    const std::vector<int> received = drain(queue);
    producer.join();
    std::printf("  pushed: 3 1 2\n  drained:");
    for (const int value : received) std::printf(" %d", value);
    const bool insertion_order = received == std::vector<int>{3, 1, 2};
    std::printf("\n  insertion order, not sorted order: %s\n", insertion_order ? "yes" : "no");

    std::printf("\n-- a full queue and a timed push --\n");
    BoundedQueue<int> full(1);
    full.push(1);
    std::printf("  push_for(2, 20ms) -> %s\n", full.push_for(2, 20ms) ? "accepted" : "timed out");
    std::printf("  size after the timeout: %zu\n", full.size());

    std::printf("\n-- close while a consumer is waiting --\n");
    BoundedQueue<int> idle(2);
    std::optional<int> woke_with;
    std::thread consumer([&idle, &woke_with] { woke_with = idle.pop(); });
    idle.close();
    consumer.join();
    std::printf("  consumer returned: %s\n", woke_with.has_value() ? "an item" : "no more items");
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
