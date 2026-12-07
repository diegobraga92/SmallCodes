/// @file
#include "ring_buffer.hpp"

#include <stdexcept>

namespace ladder {

RingBuffer::RingBuffer(std::size_t capacity) : slots_(capacity) {
    if (capacity == 0) {
        throw std::invalid_argument("RingBuffer capacity must be > 0");
    }
}

std::optional<int> RingBuffer::push(int value) noexcept {
    if (full()) {
        const int displaced = slots_[head_];  // overwrite the oldest slot, then advance past it
        slots_[head_] = value;
        head_ = (head_ + 1) % slots_.size();
        return displaced;
    }
    slots_[(head_ + size_) % slots_.size()] = value;
    ++size_;
    return std::nullopt;
}

std::optional<int> RingBuffer::pop_front() noexcept {
    if (empty()) {
        return std::nullopt;
    }
    const int value = slots_[head_];
    head_ = (head_ + 1) % slots_.size();
    --size_;
    return value;
}

std::optional<int> RingBuffer::front() const noexcept {
    if (empty()) {
        return std::nullopt;
    }
    return slots_[head_];
}

std::optional<int> RingBuffer::back() const noexcept {
    if (empty()) {
        return std::nullopt;
    }
    return slots_[(head_ + size_ - 1) % slots_.size()];
}

std::optional<int> RingBuffer::get(std::size_t index) const noexcept {
    if (index >= size_) {
        return std::nullopt;
    }
    return slots_[(head_ + index) % slots_.size()];
}

}  // namespace ladder
