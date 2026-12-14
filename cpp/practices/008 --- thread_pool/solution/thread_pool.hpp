/// @file
/// Thread pool: a fixed set of workers pulling `std::function` jobs from a queue.  `submit`
/// returns a `std::future`; a job that throws delivers the exception to `future.get()`, and
/// `stop()` drains the queue and joins, so shutdown never loses accepted work.
#pragma once

#include <condition_variable>
#include <cstddef>
#include <functional>
#include <future>
#include <memory>
#include <mutex>
#include <queue>
#include <stdexcept>
#include <thread>
#include <type_traits>
#include <utility>
#include <vector>

namespace ladder {

class ThreadPool {
public:
    explicit ThreadPool(std::size_t workers);
    ~ThreadPool();

    ThreadPool(const ThreadPool&) = delete;
    ThreadPool& operator=(const ThreadPool&) = delete;

    /// Queue `function` for execution and return a future for its result.  Throws if the pool has
    /// already been stopped.
    template <class F>
    auto submit(F&& function) -> std::future<std::invoke_result_t<F>> {
        using Result = std::invoke_result_t<F>;
        auto task = std::make_shared<std::packaged_task<Result()>>(std::forward<F>(function));
        std::future<Result> future = task->get_future();
        {
            std::lock_guard<std::mutex> lock(mutex_);
            if (stopping_) {
                throw std::runtime_error("submit on a stopped ThreadPool");
            }
            tasks_.emplace([task] { (*task)(); });
        }
        work_ready_.notify_one();
        return future;
    }

    /// Finish every queued task, then join the workers.  Idempotent.
    void stop();

private:
    void worker_loop();

    std::vector<std::thread> workers_;
    std::queue<std::function<void()>> tasks_;
    std::mutex mutex_;
    std::condition_variable work_ready_;
    bool stopping_ = false;
};

}  // namespace ladder
