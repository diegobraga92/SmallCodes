/// @file
#include "bounded_blocking_queue.hpp"

namespace ladder {

BoundedQueue::BoundedQueue(std::size_t capacity) : capacity_(capacity) {}

bool BoundedQueue::push(int value) {
    std::unique_lock<std::mutex> lock(mutex_);
    // why a `while` predicate over two conditions: a spurious wake-up must re-check both,
    // and a closed queue must unblock a producer even while it is still full.
    not_full_.wait(lock, [this] { return closed_ || items_.size() < capacity_; });
    if (closed_) {
        return false;
    }
    items_.push_back(value);
    not_empty_.notify_one();
    return true;
}

std::optional<int> BoundedQueue::pop() {
    std::unique_lock<std::mutex> lock(mutex_);
    not_empty_.wait(lock, [this] { return closed_ || !items_.empty(); });
    if (items_.empty()) {
        return std::nullopt;  // closed and fully drained
    }
    const int value = items_.front();
    items_.pop_front();
    not_full_.notify_one();
    return value;
}

void BoundedQueue::close() {
    std::lock_guard<std::mutex> lock(mutex_);
    closed_ = true;
    not_empty_.notify_all();  // wake consumers so they observe the closed-and-drained state
    not_full_.notify_all();   // wake producers so they stop blocking and return false
}

}  // namespace ladder
