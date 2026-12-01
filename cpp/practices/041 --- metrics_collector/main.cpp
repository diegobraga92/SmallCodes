/// @file
/// A metrics registry with the boring properties that matter: counters and gauges are atomics, the registry
/// hands out stable references, and a name clash between the two kinds is an error rather than a silent share.
///
/// * **The lock is for the registry, not for the numbers.** `counter(name)` takes a lock, looks the name up,
///   and returns a reference; `add()` on that reference is a single relaxed `fetch_add`. The hot path is what
///   gets called a million times a second and it must not touch a mutex -- which is the whole point of
///   resolving the handle once and keeping it.
/// * **Relaxed atomics, deliberately.** A metric is a number, not a synchronisation primitive: nobody uses
///   `requests_total` to publish a data structure to another thread. `memory_order_relaxed` gives atomicity and
///   nothing else, which is exactly the contract, and the constant says so where it appears.
/// * **Handles are stable, so the registry cannot invalidate a reference.** `std::map` plus a `unique_ptr` per
///   metric means registering a new name never moves an existing one, so a caller holding `Counter&` while
///   another thread registers something else is safe. `std::unordered_map<std::string, Counter>` rehashes and
///   invalidates every reference it ever handed out.
/// * **One kind per name.** `counter("x")` followed by `gauge("x")` throws instead of returning a different
///   object under the same name: two metrics that share a name will eventually be summed on a dashboard, and
///   the sum will be nonsense.
/// * **`snapshot()` is a copy, and it is sorted.** A scrape must not hold the registry lock while it
///   serialises, and an unsorted dump makes two scrapes impossible to diff. Sorting by name costs O(n log n)
///   per scrape and buys a stable output format.
/// * **Duplicate registration is idempotent, not an error.** `counter("requests")` twice returns the same
///   counter, because a metric is a singleton per name; modules that register defensively must not multiply the
///   counters. The registry `size()` is the observable that proves it.
/// * **A gauge is `set`, a counter is `add`.** Not cosmetic: a gauge can go down (queue depth, temperature) and
///   a counter cannot (requests served). Modelling a counter as a gauge loses the monotonicity that makes
///   `rate()` meaningful, and modelling a gauge as a counter produces nonsense sums.
/// * **Not copyable, and that is the API.** A registry owns atomic state that other threads hold references
///   into; copying it would either duplicate the handles (two registries, two truths) or share the atomics
///   behind a copy's back. Moving is fine, and is left available.

#include <algorithm>
#include <atomic>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <map>
#include <memory>
#include <mutex>
#include <shared_mutex>
#include <stdexcept>
#include <string>
#include <string_view>
#include <thread>
#include <vector>

namespace ladder {

enum class MetricKind { counter, gauge };

[[nodiscard]] constexpr std::string_view to_string(MetricKind kind) noexcept {
    return kind == MetricKind::counter ? "counter" : "gauge";
}

/// Monotonic by contract: `add` is the only writer, and nothing subtracts on the caller's behalf.
class Counter {
public:
    /// One relaxed atomic add: no lock, no ordering, no allocation.
    void add(std::int64_t delta = 1) noexcept { value_.fetch_add(delta, std::memory_order_relaxed); }
    [[nodiscard]] std::int64_t value() const noexcept { return value_.load(std::memory_order_relaxed); }

private:
    std::atomic<std::int64_t> value_{0};
};

/// A value that goes up and down: `set` and `add`, never "increment forever".
class Gauge {
public:
    void set(std::int64_t value) noexcept { value_.store(value, std::memory_order_relaxed); }
    void add(std::int64_t delta) noexcept { value_.fetch_add(delta, std::memory_order_relaxed); }
    [[nodiscard]] std::int64_t value() const noexcept { return value_.load(std::memory_order_relaxed); }

private:
    std::atomic<std::int64_t> value_{0};
};

/// One row of a scrape: stable, sorted, and independent of the registry's internals.
struct Sample {
    std::string name;
    MetricKind kind;
    std::int64_t value;

    friend bool operator<(const Sample& lhs, const Sample& rhs) { return lhs.name < rhs.name; }
};

class Metrics {
public:
    Metrics() = default;
    Metrics(const Metrics&) = delete;
    Metrics& operator=(const Metrics&) = delete;
    Metrics(Metrics&&) = default;
    Metrics& operator=(Metrics&&) = default;

    /// Resolves (or creates) a counter. The lock is taken for the lookup only; the returned reference stays
    /// valid for the registry's lifetime, so callers that care about the hot path resolve once and call `add()`.
    [[nodiscard]] Counter& counter(std::string_view name) {
        const std::lock_guard<std::shared_mutex> lock(mutex_);
        return *entry_for(name, MetricKind::counter).counter;
    }

    /// The same for a gauge. A name already registered as a counter throws.
    [[nodiscard]] Gauge& gauge(std::string_view name) {
        const std::lock_guard<std::shared_mutex> lock(mutex_);
        return *entry_for(name, MetricKind::gauge).gauge;
    }

    /// A sorted copy of every metric, safe to serialise after the lock has been released.
    [[nodiscard]] std::vector<Sample> snapshot() const {
        std::vector<Sample> samples;
        {
            const std::shared_lock<std::shared_mutex> read_lock(mutex_);
            samples.reserve(metrics_.size());
            for (const auto& [name, entry] : metrics_) {
                const std::int64_t value =
                    entry.kind == MetricKind::counter ? entry.counter->value() : entry.gauge->value();
                samples.push_back(Sample{name, entry.kind, value});
            }
        }
        std::sort(samples.begin(), samples.end());
        return samples;
    }

    [[nodiscard]] std::size_t size() const {
        const std::shared_lock<std::shared_mutex> read_lock(mutex_);
        return metrics_.size();
    }

private:
    struct Entry {
        MetricKind kind;
        std::unique_ptr<Counter> counter = std::make_unique<Counter>();
        std::unique_ptr<Gauge> gauge = std::make_unique<Gauge>();
    };

    /// Called with the lock held. A duplicate name returns the existing entry; a kind clash is an exception,
    /// because a counter and a gauge sharing one name will be summed by somebody.
    Entry& entry_for(std::string_view name, MetricKind kind) {
        if (name.empty()) throw std::invalid_argument("a metric needs a name");
        const auto found = metrics_.find(std::string{name});
        if (found != metrics_.end()) {
            if (found->second.kind != kind) {
                throw std::invalid_argument("the name '" + std::string{name} + "' is already a " +
                                            std::string{to_string(found->second.kind)});
            }
            return found->second;
        }
        return metrics_.emplace(std::string{name}, Entry{kind}).first->second;
    }

    mutable std::shared_mutex mutex_;
    std::map<std::string, Entry> metrics_;
};

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::Counter;
using ladder::Gauge;
using ladder::MetricKind;
using ladder::Metrics;
using ladder::Sample;
using ladder::to_string;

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

void test_counters_accumulate_and_gauges_are_set() {
    Metrics metrics;
    Counter& requests = metrics.counter("requests_total");
    Gauge& depth = metrics.gauge("queue_depth");

    requests.add();
    requests.add(4);
    check_eq(requests.value(), std::int64_t{5}, "a counter accumulates");

    depth.set(7);
    check_eq(depth.value(), std::int64_t{7}, "a gauge is set, not accumulated");
    depth.add(-3);
    check_eq(depth.value(), std::int64_t{4}, "and can go down, which is what makes it a gauge");
    depth.set(0);
    check_eq(depth.value(), std::int64_t{0}, "set replaces whatever was there");
}

void test_registration_is_idempotent_and_kind_clashes_are_refused() {
    Metrics metrics;
    Counter& first = metrics.counter("shared_total");
    Counter& second = metrics.counter("shared_total");
    check(&first == &second, "registering the same counter twice returns the same object");
    check_eq(metrics.size(), std::size_t{1}, "and the registry still holds one metric");

    bool threw = false;
    try {
        (void)metrics.gauge("shared_total");
    } catch (const std::invalid_argument&) {
        threw = true;
    }
    check(threw, "the same name as a different kind is refused");

    threw = false;
    try {
        (void)metrics.counter("");
    } catch (const std::invalid_argument&) {
        threw = true;
    }
    check(threw, "an empty name is refused");
}

void test_a_snapshot_is_sorted_and_detached() {
    Metrics metrics;
    metrics.counter("zeta_total").add(3);
    metrics.gauge("alpha_depth").set(-2);
    metrics.counter("middle_total").add(1);

    const std::vector<Sample> samples = metrics.snapshot();
    check_eq(samples.size(), std::size_t{3}, "three metrics in the snapshot");
    check_eq(samples[0].name, std::string{"alpha_depth"}, "sorted by name, first");
    check_eq(samples[1].name, std::string{"middle_total"}, "then the middle one");
    check_eq(samples[2].name, std::string{"zeta_total"}, "then the last");
    check_eq(samples[0].kind, MetricKind::gauge, "the kind travels with the sample");
    check_eq(samples[0].value, std::int64_t{-2}, "and a gauge may be negative");

    metrics.counter("middle_total").add(41);
    check_eq(samples[1].value, std::int64_t{1}, "the snapshot is a copy: later writes do not change it");
    check_eq(metrics.snapshot()[1].value, std::int64_t{42}, "a new snapshot sees the new value");
}

void test_references_stay_valid_when_other_metrics_are_registered() {
    Metrics metrics;
    Counter& requests = metrics.counter("requests_total");
    requests.add(10);

    // Registering many new names must not move the one we are holding: this is what `std::map` plus a
    // `unique_ptr` per metric buys over a map of values.
    for (int i = 0; i < 100; ++i) {
        metrics.counter("late_total_" + std::to_string(i)).add(1);
    }

    requests.add(5);
    check_eq(requests.value(), std::int64_t{15}, "the reference still points at the same counter");
    check_eq(metrics.counter("requests_total").value(), std::int64_t{15},
             "and the registry agrees with it");
    check_eq(metrics.size(), std::size_t{101}, "101 metrics are registered");
}

void test_eight_threads_share_one_counter_without_losing_an_increment() {
    Metrics metrics;
    Counter& shared = metrics.counter("events_total");

    constexpr int kThreads = 8;
    constexpr int kIncrements = 10000;
    std::vector<std::thread> workers;
    workers.reserve(kThreads);
    for (int t = 0; t < kThreads; ++t) {
        workers.emplace_back([&shared, &metrics, t] {
            // Registering from eight threads at once exercises the registry lock; the increments after it
            // exercise the lock-free hot path. Both have to be correct, and they are different problems.
            Counter& mine = metrics.counter("worker_total_" + std::to_string(t));
            for (int i = 0; i < kIncrements; ++i) {
                mine.add(1);
                shared.add(1);
            }
        });
    }
    for (std::thread& worker : workers) worker.join();

    check_eq(shared.value(), static_cast<std::int64_t>(kThreads) * kIncrements,
             "eight threads times ten thousand increments, with none lost");
    check_eq(metrics.size(), static_cast<std::size_t>(kThreads) + 1, "and the registry holds one per worker");
    bool every_worker_counted = true;
    for (int t = 0; t < kThreads; ++t) {
        if (metrics.counter("worker_total_" + std::to_string(t)).value() != kIncrements) {
            every_worker_counted = false;
        }
    }
    check(every_worker_counted, "and each worker's own counter is exact too");
}

int run_tests() {
    test_counters_accumulate_and_gauges_are_set();
    test_registration_is_idempotent_and_kind_clashes_are_refused();
    test_a_snapshot_is_sorted_and_detached();
    test_references_stay_valid_when_other_metrics_are_registered();
    test_eight_threads_share_one_counter_without_losing_an_increment();
    return failures == 0 ? 0 : 1;
}

/// The demo is one scrape in the exposition format a monitoring system would actually read.
void demo() {
    Metrics metrics;
    Counter& requests = metrics.counter("http_requests_total");
    Counter& errors = metrics.counter("http_errors_total");
    Gauge& in_flight = metrics.gauge("http_in_flight");

    for (int i = 0; i < 20; ++i) {
        requests.add();
        in_flight.add(1);
        if (i % 7 == 3) errors.add();
        in_flight.add(-1);
    }
    in_flight.set(2);

    std::printf("-- scrape of %zu metrics --\n", metrics.size());
    std::printf("  # TYPE %-24s %s\n", "http_errors_total", "counter");
    for (const Sample& sample : metrics.snapshot()) {
        std::printf("  %-26s %lld  # %s\n", sample.name.c_str(), static_cast<long long>(sample.value),
                    std::string{to_string(sample.kind)}.c_str());
    }

    const std::int64_t total = requests.value();
    const std::int64_t failed = errors.value();
    std::printf("  error rate: %.1f%% of %lld requests\n",
                total == 0 ? 0.0 : 100.0 * static_cast<double>(failed) / static_cast<double>(total),
                static_cast<long long>(total));

    std::printf("\n-- the same snapshot after a second thread of work --\n");
    std::thread more([&requests] {
        for (int i = 0; i < 100; ++i) requests.add();
    });
    more.join();
    std::printf("  http_requests_total is now %lld\n", static_cast<long long>(requests.value()));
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
    return status;
}
