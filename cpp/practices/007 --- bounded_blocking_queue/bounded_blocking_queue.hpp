/// @file
/// Bounded blocking queue: producers block while full, consumers block while empty, and `close()`
/// wakes everyone so shutdown never hangs.  The buffer is trivial; the item is the coordination.
#pragma once

#include <condition_variable>
#include <cstddef>
#include <deque>
#include <mutex>
#include <optional>

namespace ladder {

class BoundedQueue {
public:
    explicit BoundedQueue(std::size_t capacity);

    /// Push `value`, blocking while the queue is full.  Returns `false` (and stores nothing) if
    /// the queue is closed.
    bool push(int value);

    /// Pop the oldest value, blocking while empty.  Returns `nullopt` once the queue is closed
    /// *and* drained.
    std::optional<int> pop();

    /// No more pushes will be accepted; consumers still receive everything already queued.
    void close();

    [[nodiscard]] bool closed() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return closed_;
    }

    [[nodiscard]] std::size_t size() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return items_.size();
    }

private:
    mutable std::mutex mutex_;
    std::condition_variable not_full_;
    std::condition_variable not_empty_;
    std::deque<int> items_;
    std::size_t capacity_;
    bool closed_ = false;
};

}  // namespace ladder
