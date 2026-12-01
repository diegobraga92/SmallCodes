#pragma once

#include <condition_variable>
#include <mutex>
#include <optional>
#include <queue>
#include <utility>

namespace vehicle {

// A small thread-safe queue.
//
// Producer threads call push().
// A worker thread calls wait_and_pop().
// close() tells the worker that no more items will arrive.
template <typename T>
class EventQueue {
public:
    bool push(T item) {
        {
            std::lock_guard<std::mutex> lock(mutex_);

            // Once closed, reject new work. This gives shutdown a clear boundary.
            if (closed_) {
                return false;
            }

            queue_.push(std::move(item));
        }

        // Notify after releasing the lock so the awakened thread can acquire it.
        condition_.notify_one();
        return true;
    }

    std::optional<T> wait_and_pop() {
        std::unique_lock<std::mutex> lock(mutex_);

        // wait() releases the mutex while sleeping and reacquires it before
        // returning. The predicate handles spurious wakeups safely.
        condition_.wait(lock, [this] {
            return closed_ || !queue_.empty();
        });

        // If closed and empty, there will never be more work.
        if (queue_.empty()) {
            return std::nullopt;
        }

        T item = std::move(queue_.front());
        queue_.pop();
        return item;
    }

    void close() {
        {
            std::lock_guard<std::mutex> lock(mutex_);
            closed_ = true;
        }

        // Wake all workers: they must be able to exit during shutdown.
        condition_.notify_all();
    }

private:
    std::mutex mutex_;
    std::condition_variable condition_;
    std::queue<T> queue_;
    bool closed_{false};
};

} // namespace vehicle
