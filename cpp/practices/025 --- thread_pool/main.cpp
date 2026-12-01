/// @file
/// A thread pool that propagates *results* and *exceptions*, not just "the work happened".
///
/// * **`std::packaged_task` is the bridge, and it is move-only.** The job queue stores
///   `std::function<void()>`, which requires a copyable callable, while a `packaged_task` is
///   move-only. The fix is one `shared_ptr`: the queue holds a copyable handle to a single
///   `packaged_task`, so the callable inside it can capture move-only state (`unique_ptr`,
///   `promise`) and still be queued.
/// * **`get_future()` before `push`, never after.** If the job is queued first and a worker runs it
///   before the submitter asks for the future, the result already exists -- harmless for a
///   `packaged_task`, fatal for a raw `std::promise` (`get_future` twice throws). Taking the future
///   first makes the submit path correct for both.
/// * **A task's exception belongs to its future.** `packaged_task::operator()` stores the exception
///   in the shared state instead of throwing, so one failing task cannot kill a worker and silently
///   shrink the pool to `N-1` threads -- the failure surfaces at `future.get()`.
/// * **Shutdown drains before it joins.** `stop()` closes the queue (no new jobs) and lets the
///   workers finish everything already queued, then joins. Killing the workers instead leaves
///   futures whose `get()` throws `broken_promise`: a shutdown bug reported as a task bug.
/// * **The destructor is `stop()`.** The pool owns the threads, so the pool must join them; a
///   forgotten join is a `std::terminate` at scope exit.
/// * **The queue is bounded.** An unbounded pool queue converts "producers are faster than workers"
///   into "the process ran out of memory"; a bounded one converts it into a blocked submitter, which
///   is visible in a stack trace. `backlog()` reports the depth.
/// * **`submit` after `stop` throws** rather than returning a future that can never be satisfied. A
///   permanently pending future is the worst outcome available: it deadlocks the caller instead of
///   telling it that the pool is gone.

#include <atomic>
#include <condition_variable>
#include <cstddef>
#include <cstdio>
#include <deque>
#include <functional>
#include <future>
#include <memory>
#include <mutex>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <thread>
#include <type_traits>
#include <utility>
#include <vector>

namespace ladder {

using Job = std::function<void()>;

/// The pool's internal queue: bounded, closeable, `Job`-shaped. Item 024 is the full version of this
/// class; here it stays minimal because the pool is the subject.
class JobQueue {
public:
    explicit JobQueue(std::size_t capacity) : capacity_(capacity) {}

    void push(Job job) {
        std::unique_lock<std::mutex> lock(mutex_);
        not_full_.wait(lock, [this] { return closed_ || queue_.size() < capacity_; });
        if (closed_) throw std::runtime_error("thread pool is stopped");
        queue_.push_back(std::move(job));
        lock.unlock();
        not_empty_.notify_one();
    }

    std::optional<Job> pop() {
        std::unique_lock<std::mutex> lock(mutex_);
        not_empty_.wait(lock, [this] { return closed_ || !queue_.empty(); });
        if (queue_.empty()) return std::nullopt;
        Job job = std::move(queue_.front());
        queue_.pop_front();
        lock.unlock();
        not_full_.notify_one();
        return job;
    }

    void close() {
        {
            const std::lock_guard<std::mutex> lock(mutex_);
            closed_ = true;
        }
        not_empty_.notify_all();
        not_full_.notify_all();
    }

    [[nodiscard]] std::size_t size() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return queue_.size();
    }

private:
    mutable std::mutex mutex_;
    std::condition_variable not_empty_;
    std::condition_variable not_full_;
    std::deque<Job> queue_;
    const std::size_t capacity_;
    bool closed_ = false;
};

class ThreadPool {
public:
    explicit ThreadPool(unsigned workers, std::size_t capacity = 64) : jobs_(capacity) {
        if (workers == 0) throw std::invalid_argument("a pool needs at least one worker");
        workers_.reserve(workers);
        for (unsigned i = 0; i < workers; ++i) {
            workers_.emplace_back([this] { worker_loop(); });
        }
    }

    ~ThreadPool() { stop(); }

    ThreadPool(const ThreadPool&) = delete;
    ThreadPool& operator=(const ThreadPool&) = delete;

    /// Queues `fn` and returns the future of its result. Blocks while the backlog is full.
    template <class F>
    auto submit(F&& fn) -> std::future<std::invoke_result_t<std::decay_t<F>>> {
        using R = std::invoke_result_t<std::decay_t<F>>;

        auto task = std::make_shared<std::packaged_task<R()>>(std::forward<F>(fn));
        std::future<R> result = task->get_future();
        jobs_.push([task] { (*task)(); });
        return result;
    }

    /// Closes the queue, drains it, joins the workers. Idempotent, and called by the destructor.
    void stop() {
        if (stopped_.exchange(true, std::memory_order_acq_rel)) return;
        jobs_.close();
        for (std::thread& worker : workers_) {
            if (worker.joinable()) worker.join();
        }
    }

    [[nodiscard]] std::size_t worker_count() const noexcept { return workers_.size(); }
    [[nodiscard]] std::size_t backlog() const { return jobs_.size(); }
    [[nodiscard]] bool stopped() const noexcept { return stopped_.load(std::memory_order_acquire); }

private:
    void worker_loop() {
        while (std::optional<Job> job = jobs_.pop()) {
            // Every job is a packaged_task, which stores its own exception; a job that threw out of
            // here would take the worker down with it, so the loop is defensive anyway.
            try {
                (*job)();
            } catch (...) {
                // Unreachable for packaged_task jobs: the exception is in the task's shared state.
            }
        }
    }

    JobQueue jobs_;
    std::vector<std::thread> workers_;
    std::atomic<bool> stopped_{false};
};

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::ThreadPool;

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

void test_results_come_back() {
    ThreadPool pool(4);
    check_eq(pool.worker_count(), std::size_t{4}, "the pool is the size that was asked for");

    std::vector<std::future<int>> futures;
    futures.reserve(100);
    for (int i = 1; i <= 100; ++i) futures.push_back(pool.submit([i] { return i * i; }));

    long long sum = 0;
    for (std::future<int>& future : futures) sum += future.get();
    check_eq(sum, 338350LL, "the futures carry real results, not just completion");
    check_eq(pool.backlog(), std::size_t{0}, "and the backlog is empty once they are all consumed");
}

void test_every_task_runs_exactly_once() {
    constexpr int kTasks = 500;
    ThreadPool pool(4);
    std::atomic<int> ran{0};

    std::vector<std::future<void>> futures;
    futures.reserve(kTasks);
    for (int i = 0; i < kTasks; ++i) {
        futures.push_back(pool.submit([&ran] { ran.fetch_add(1, std::memory_order_relaxed); }));
    }
    for (std::future<void>& future : futures) future.get();

    check_eq(ran.load(), kTasks, "no task was dropped and none was run twice");
}

void test_exceptions_reach_the_caller() {
    ThreadPool pool(2);
    std::string message;
    try {
        pool.submit([]() -> int { throw std::runtime_error("boom"); }).get();
    } catch (const std::runtime_error& error) {
        message = error.what();
    }
    check_eq(message, std::string{"boom"}, "a task's exception is rethrown by get()");

    check_eq(pool.submit([] { return 7; }).get(), 7,
             "and a failed task does not take a worker with it");
}

void test_void_tasks_are_supported() {
    ThreadPool pool(2);
    bool ran = false;
    std::future<void> future = pool.submit([&ran] { ran = true; });
    future.get();
    check(ran, "a task returning void still synchronises through get()");
}

void test_move_only_state_can_be_captured() {
    ThreadPool pool(1);
    auto payload = std::make_unique<int>(42);
    std::future<int> future = pool.submit([owned = std::move(payload)] { return *owned; });

    check_eq(future.get(), 42, "the shared_ptr bridge lets a move-only callable be queued");
    check(payload == nullptr, "and the original owner really did give it up");
}

void test_submit_is_thread_safe_from_many_producers() {
    constexpr int kProducers = 4;
    constexpr int kPerProducer = 100;
    ThreadPool pool(3);

    std::vector<int> sums(kProducers, 0);
    std::vector<std::thread> producers;
    producers.reserve(kProducers);
    for (int p = 0; p < kProducers; ++p) {
        producers.emplace_back([&pool, &sums, p] {
            for (int i = 0; i < kPerProducer; ++i) {
                sums[p] += pool.submit([p, i] { return p * kPerProducer + i; }).get();
            }
        });
    }
    for (std::thread& producer : producers) producer.join();

    int total = 0;
    for (const int sum : sums) total += sum;
    check_eq(total, (kProducers * kPerProducer) * (kProducers * kPerProducer - 1) / 2,
             "four threads submitting at once lose nothing");
}

void test_stop_drains_pending_work() {
    ThreadPool pool(2);
    std::vector<std::future<int>> futures;
    for (int i = 0; i < 20; ++i) futures.push_back(pool.submit([i] { return i; }));

    pool.stop();
    check(pool.stopped(), "stop() flips the flag");

    int sum = 0;
    for (std::future<int>& future : futures) sum += future.get();
    check_eq(sum, 190, "stop() drains the queue before it joins: no broken_promise");

    bool threw = false;
    try {
        pool.submit([] { return 1; }).get();
    } catch (const std::runtime_error&) {
        threw = true;
    }
    check(threw, "submitting after stop() is refused instead of returning a dead future");

    pool.stop();
    check(pool.stopped(), "stop() is idempotent");
}

void test_destructor_drains_and_joins() {
    std::future<int> escaped;
    {
        ThreadPool pool(2);
        escaped = pool.submit([] { return 1234; });
    }  // ~ThreadPool: close, drain, join
    check_eq(escaped.get(), 1234, "the destructor drains: the future is still satisfiable");
}

void test_zero_workers_is_rejected() {
    bool threw = false;
    try {
        const ThreadPool pool(0);
        (void)pool;
    } catch (const std::invalid_argument&) {
        threw = true;
    }
    check(threw, "a pool with no workers would accept work nobody can run");
}

int run_tests() {
    test_results_come_back();
    test_every_task_runs_exactly_once();
    test_exceptions_reach_the_caller();
    test_void_tasks_are_supported();
    test_move_only_state_can_be_captured();
    test_submit_is_thread_safe_from_many_producers();
    test_stop_drains_pending_work();
    test_destructor_drains_and_joins();
    test_zero_workers_is_rejected();
    return failures == 0 ? 0 : 1;
}

void demo() {
    std::printf("-- a pool of four, ten squares --\n");
    ThreadPool pool(4);
    std::vector<std::future<int>> futures;
    for (int i = 1; i <= 10; ++i) futures.push_back(pool.submit([i] { return i * i; }));

    std::printf("  ");
    for (std::future<int>& future : futures) std::printf("%d ", future.get());
    std::printf("\n  workers: %zu, backlog now: %zu\n", pool.worker_count(), pool.backlog());

    std::printf("\n-- a task that throws --\n");
    try {
        pool.submit([]() -> int { throw std::runtime_error("boom"); }).get();
    } catch (const std::runtime_error& error) {
        std::printf("  caught at get(): %s\n", error.what());
    }
    std::printf("  the pool still answers: %d\n", pool.submit([] { return 7; }).get());

    std::printf("\n-- shutdown with work in flight --\n");
    std::vector<std::future<int>> pending;
    for (int i = 0; i < 20; ++i) pending.push_back(pool.submit([i] { return i; }));
    pool.stop();
    int sum = 0;
    for (std::future<int>& future : pending) sum += future.get();
    std::printf("  queued 20, drained 20, sum of the results: %d\n", sum);
    std::printf("  stopped: %s\n", pool.stopped() ? "yes" : "no");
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
