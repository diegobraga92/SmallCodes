/// @file
/// Producers -> bounded queue -> N workers -> per-request reply, with a shutdown that drains.
///
/// This is `examples/request_queue.cpp` grown up. That seed already has the two condition variables
/// and the draining exit condition, so the *mechanics* are right; what it does not have is a way to
/// get an answer back per request (it prints), a bound it can report, or a shutdown that a submitter
/// can observe instead of silently dropping the request.
///
/// * **The reply channel travels with the request.** A `Request` owns a `std::promise<Response>`, so
///   the caller gets a `std::future<Response>` at submit time and the worker satisfies it on
///   whichever thread picked the request up. There is no shared "results" queue, no correlation
///   table, and no request id to match by hand.
/// * **A move-only request is the point.** `std::promise` is move-only, so `Request` is move-only, so
///   the queue cannot copy requests around -- which is also what stops a request from being processed
///   twice by accident.
/// * **A handler that throws still replies.** The worker catches the exception and replies with
///   `failed = true` and the message. If it let the exception escape instead, the promise would be
///   destroyed with the request and the caller would see `broken_promise` -- a shutdown-shaped error
///   for a handler bug, which is the worst possible diagnosis.
/// * **Shutdown means "no new submissions", and the workers drain.** `shutdown()` sets the flag and
///   wakes both sides; a submitter sees it and gets `std::nullopt` instead of blocking forever; the
///   workers keep taking requests until the queue is empty and only then exit.
/// * **Observability is part of the design.** `max_queue_depth()` is a CAS-max over every observed
///   depth (the loop from item 023), so "the queue never exceeded its capacity" is an assertion, not
///   a hope.
/// * **The work is injected.** The pipeline takes a `Handler` instead of hard-coding a sleep, which
///   is what makes the tests exact: no timing, no `sleep_for`, no "probably done by now".

#include <atomic>
#include <condition_variable>
#include <cstddef>
#include <cstdio>
#include <deque>
#include <functional>
#include <future>
#include <mutex>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <thread>
#include <utility>
#include <vector>

namespace ladder {

struct Response {
    int request_id = 0;
    unsigned worker = 0;
    std::string payload;
    bool failed = false;
};

/// A unit of work that carries its own reply channel. Move-only, because a promise is.
class Request {
public:
    Request(int id, std::promise<Response> reply) : id_(id), reply_(std::move(reply)) {}

    Request(Request&&) noexcept = default;
    Request& operator=(Request&&) noexcept = default;
    Request(const Request&) = delete;
    Request& operator=(const Request&) = delete;

    [[nodiscard]] int id() const noexcept { return id_; }

    /// Satisfies the caller's future. Called exactly once, by exactly one worker.
    void reply(Response response) { reply_.set_value(std::move(response)); }

private:
    int id_;
    std::promise<Response> reply_;
};

/// What a worker does with a request. Injected so the tests can be exact and fast.
using Handler = std::function<std::string(int request_id, unsigned worker)>;

class RequestPipeline {
public:
    RequestPipeline(unsigned workers, std::size_t capacity, Handler handler)
        : capacity_(capacity), handler_(std::move(handler)) {
        if (workers == 0) throw std::invalid_argument("a pipeline needs at least one worker");
        if (capacity == 0) throw std::invalid_argument("a pipeline needs a positive capacity");
        workers_.reserve(workers);
        for (unsigned i = 0; i < workers; ++i) {
            workers_.emplace_back([this, i] { worker_loop(i); });
        }
    }

    ~RequestPipeline() {
        shutdown();
        join();
    }

    RequestPipeline(const RequestPipeline&) = delete;
    RequestPipeline& operator=(const RequestPipeline&) = delete;

    /// Blocks while the queue is full. `nullopt` means the pipeline is shutting down and the request
    /// was *not* accepted.
    std::optional<std::future<Response>> submit(int request_id) {
        std::promise<Response> promise;
        std::future<Response> future = promise.get_future();

        std::unique_lock<std::mutex> lock(mutex_);
        not_full_.wait(lock, [this] { return shutting_down_ || queue_.size() < capacity_; });
        if (shutting_down_) return std::nullopt;

        queue_.emplace_back(request_id, std::move(promise));
        const std::size_t depth = queue_.size();
        lock.unlock();

        note_depth(depth);
        not_empty_.notify_one();
        return future;
    }

    void shutdown() {
        {
            const std::lock_guard<std::mutex> lock(mutex_);
            shutting_down_ = true;
        }
        not_empty_.notify_all();
        not_full_.notify_all();
    }

    void join() {
        for (std::thread& worker : workers_) {
            if (worker.joinable()) worker.join();
        }
    }

    [[nodiscard]] std::size_t processed() const noexcept {
        return processed_.load(std::memory_order_relaxed);
    }
    [[nodiscard]] std::size_t max_queue_depth() const noexcept {
        return max_depth_.load(std::memory_order_relaxed);
    }
    [[nodiscard]] std::size_t queued() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return queue_.size();
    }
    [[nodiscard]] std::size_t capacity() const noexcept { return capacity_; }
    [[nodiscard]] std::size_t worker_count() const noexcept { return workers_.size(); }
    [[nodiscard]] bool shutting_down() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return shutting_down_;
    }

private:
    /// Takes the next request, or `nullopt` once the queue is closed *and* empty.
    std::optional<Request> take() {
        std::unique_lock<std::mutex> lock(mutex_);
        not_empty_.wait(lock, [this] { return shutting_down_ || !queue_.empty(); });
        if (queue_.empty()) return std::nullopt;

        Request request = std::move(queue_.front());
        queue_.pop_front();
        lock.unlock();
        not_full_.notify_one();
        return request;
    }

    void worker_loop(unsigned worker) {
        while (std::optional<Request> request = take()) {
            Response response;
            response.request_id = request->id();
            response.worker = worker;
            try {
                response.payload = handler_(request->id(), worker);
            } catch (const std::exception& error) {
                // The caller asked a question; an exception is an answer, not a reason to vanish.
                response.payload = error.what();
                response.failed = true;
            } catch (...) {
                response.payload = "unknown exception";
                response.failed = true;
            }
            request->reply(std::move(response));
            processed_.fetch_add(1, std::memory_order_relaxed);
        }
    }

    /// CAS-max: the same retry shape as item 023's counter, applied to "remember the largest".
    void note_depth(std::size_t depth) noexcept {
        std::size_t seen = max_depth_.load(std::memory_order_relaxed);
        while (depth > seen &&
               !max_depth_.compare_exchange_weak(seen, depth, std::memory_order_relaxed,
                                                 std::memory_order_relaxed)) {
            // `seen` was refreshed by the failed exchange; compare again.
        }
    }

    mutable std::mutex mutex_;
    std::condition_variable not_empty_;
    std::condition_variable not_full_;
    std::deque<Request> queue_;
    const std::size_t capacity_;
    Handler handler_;
    std::vector<std::thread> workers_;
    std::atomic<std::size_t> processed_{0};
    std::atomic<std::size_t> max_depth_{0};
    bool shutting_down_ = false;
};

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::RequestPipeline;
using ladder::Response;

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

void test_every_request_gets_its_own_response() {
    RequestPipeline pipeline(4, 8, [](int id, unsigned worker) {
        return "request " + std::to_string(id) + " by worker " + std::to_string(worker);
    });

    constexpr int kRequests = 200;
    std::vector<std::future<Response>> futures;
    futures.reserve(kRequests);
    for (int id = 0; id < kRequests; ++id) {
        std::optional<std::future<Response>> future = pipeline.submit(id);
        check(future.has_value(), "the request was accepted");
        if (future) futures.push_back(std::move(*future));
    }

    std::vector<int> seen(kRequests, 0);
    bool payloads_match = true;
    for (std::future<Response>& future : futures) {
        const Response response = future.get();
        if (response.request_id >= 0 && response.request_id < kRequests) {
            ++seen[response.request_id];
        }
        const std::string expected = "request " + std::to_string(response.request_id) +
                                     " by worker " + std::to_string(response.worker);
        if (response.payload != expected || response.failed) payloads_match = false;
    }

    bool each_exactly_once = true;
    for (const int count : seen) each_exactly_once = each_exactly_once && count == 1;
    check(each_exactly_once, "every request is answered exactly once");
    check(payloads_match, "and the answer describes the request it belongs to");
    check_eq(pipeline.processed(), std::size_t{kRequests}, "the pipeline counted every job");
}

void test_work_is_spread_across_all_workers() {
    constexpr unsigned kWorkers = 4;
    std::promise<void> gate_source;
    const std::shared_future<void> gate = gate_source.get_future().share();
    std::atomic<int> started{0};

    RequestPipeline pipeline(kWorkers, 16, [&started, gate](int id, unsigned) {
        started.fetch_add(1, std::memory_order_relaxed);
        gate.wait();
        return std::to_string(id);
    });

    std::vector<std::future<Response>> futures;
    for (int id = 0; id < 8; ++id) {
        std::optional<std::future<Response>> future = pipeline.submit(id);
        if (future) futures.push_back(std::move(*future));
    }

    // Eight requests, four workers, all of them parked inside the handler: a bounded spin that
    // fails the test instead of hanging if the pipeline ever stops handing out work.
    for (int spin = 0; spin < 10'000'000 && started.load() < static_cast<int>(kWorkers); ++spin) {
        std::this_thread::yield();
    }
    check_eq(started.load(), static_cast<int>(kWorkers),
             "every worker picked up a request concurrently");
    gate_source.set_value();

    std::vector<bool> used(kWorkers, false);
    for (std::future<Response>& future : futures) {
        const Response response = future.get();
        if (response.worker < kWorkers) used[response.worker] = true;
    }

    bool all_used = true;
    for (const bool worker_used : used) all_used = all_used && worker_used;
    check(all_used, "the work really was distributed over all four workers");
}

void test_a_failing_handler_still_replies() {
    RequestPipeline pipeline(2, 4, [](int id, unsigned) -> std::string {
        if (id == 2) throw std::runtime_error("handler exploded");
        return std::to_string(id);
    });

    std::optional<std::future<Response>> failing = pipeline.submit(2);
    std::optional<std::future<Response>> fine = pipeline.submit(3);
    check(failing.has_value() && fine.has_value(), "both requests were accepted");

    const Response failed = failing->get();
    check(failed.failed, "the failure is reported in the response, not as a broken promise");
    check_eq(failed.payload, std::string{"handler exploded"}, "with the handler's own message");
    check(!fine->get().failed, "and the next request is unaffected");
    check(pipeline.submit(0).has_value(), "the pipeline keeps accepting work afterwards");
}

void test_shutdown_refuses_new_requests() {
    RequestPipeline pipeline(2, 4, [](int id, unsigned) { return std::to_string(id); });
    pipeline.shutdown();
    check(pipeline.shutting_down(), "shutdown() flips the flag");
    check(!pipeline.submit(1).has_value(),
          "a submit after shutdown returns nullopt instead of blocking or lying");
}

void test_shutdown_drains_in_flight_work() {
    constexpr int kRequests = 50;
    RequestPipeline pipeline(3, 32, [](int id, unsigned) { return std::to_string(id); });

    std::vector<std::future<Response>> futures;
    futures.reserve(kRequests);
    for (int id = 0; id < kRequests; ++id) {
        std::optional<std::future<Response>> future = pipeline.submit(id);
        if (future) futures.push_back(std::move(*future));
    }

    pipeline.shutdown();
    pipeline.join();

    int answered = 0;
    for (std::future<Response>& future : futures) {
        if (future.get().request_id >= 0) ++answered;
    }
    check_eq(answered, kRequests, "everything queued before the shutdown was still processed");
    check_eq(pipeline.processed(), std::size_t{kRequests}, "and counted");
    check_eq(pipeline.queued(), std::size_t{0}, "the queue is empty after the drain");
}

void test_backpressure_bounds_the_queue() {
    constexpr std::size_t kCapacity = 2;
    constexpr int kRequests = 20;

    std::promise<void> gate_source;
    const std::shared_future<void> gate = gate_source.get_future().share();
    std::atomic<int> started{0};

    RequestPipeline pipeline(1, kCapacity, [&started, gate](int id, unsigned) {
        started.fetch_add(1, std::memory_order_relaxed);
        gate.wait();
        return std::to_string(id);
    });

    std::vector<std::future<Response>> futures(kRequests);
    std::thread submitter([&pipeline, &futures] {
        for (int id = 0; id < kRequests; ++id) {
            std::optional<std::future<Response>> future = pipeline.submit(id);
            if (future) futures[id] = std::move(*future);
        }
    });

    // The single worker is parked, so the only way all twenty submissions can finish is the
    // submitter blocking on the full queue -- which is exactly the backpressure under test.
    for (int spin = 0; spin < 10'000'000 && started.load() < 1; ++spin) std::this_thread::yield();
    gate_source.set_value();
    submitter.join();

    std::size_t answered = 0;
    for (std::future<Response>& future : futures) {
        if (future.valid() && future.get().request_id >= 0) ++answered;
    }
    check_eq(answered, std::size_t{kRequests}, "the blocked submitter eventually delivered all 20");
    check(pipeline.max_queue_depth() <= pipeline.capacity(),
          "the queue never exceeded the capacity it advertised");
    check(pipeline.max_queue_depth() > 0, "and the depth was observed to be non-zero");
}

void test_zero_workers_is_rejected() {
    bool threw = false;
    try {
        const RequestPipeline pipeline(0, 4, [](int, unsigned) { return std::string{}; });
        (void)pipeline;
    } catch (const std::invalid_argument&) {
        threw = true;
    }
    check(threw, "a pipeline with no workers cannot answer anything");
}

int run_tests() {
    test_every_request_gets_its_own_response();
    test_work_is_spread_across_all_workers();
    test_a_failing_handler_still_replies();
    test_shutdown_refuses_new_requests();
    test_shutdown_drains_in_flight_work();
    test_backpressure_bounds_the_queue();
    test_zero_workers_is_rejected();
    return failures == 0 ? 0 : 1;
}

void demo() {
    std::puts("== a tiny request pipeline ==");
    RequestPipeline pipeline(3, 4, [](int id, unsigned worker) {
        return "served request " + std::to_string(id) + " on worker " + std::to_string(worker);
    });

    std::puts("-- three producers, eight requests each --");
    std::vector<std::thread> producers;
    std::vector<std::future<Response>> futures(24);
    for (int producer = 0; producer < 3; ++producer) {
        producers.emplace_back([&pipeline, &futures, producer] {
            for (int n = 0; n < 8; ++n) {
                const int id = producer * 8 + n;
                std::optional<std::future<Response>> future = pipeline.submit(id);
                if (future) futures[id] = std::move(*future);
            }
        });
    }
    for (std::thread& producer : producers) producer.join();

    for (std::future<Response>& future : futures) {
        if (!future.valid()) continue;
        const Response response = future.get();
        std::printf("   %s%s\n", response.payload.c_str(), response.failed ? "  [failed]" : "");
    }
    std::printf("   processed=%zu  peak queue depth=%zu (capacity %zu)\n", pipeline.processed(),
                pipeline.max_queue_depth(), pipeline.capacity());

    std::puts("-- shutdown: no new submissions, in-flight work still drains --");
    pipeline.shutdown();
    std::printf("   submit after shutdown accepted? %s\n",
                pipeline.submit(999).has_value() ? "yes" : "no (std::nullopt)");
    pipeline.join();
    std::printf("   after join: processed=%zu  queued=%zu\n", pipeline.processed(), pipeline.queued());
}

}  // namespace

int main(int argc, char** argv) {
    const std::string_view mode = argc > 1 ? std::string_view{argv[1]} : std::string_view{};
    if (mode == "--selftest") {
        const int result = run_tests();
        if (result == 0) std::puts("all producer_consumer tests passed");
        return result;
    }
    demo();
    return 0;
}
