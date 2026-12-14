/// @file
/// Ring buffer with wraparound: a fixed-capacity FIFO that never shifts elements.  A write index
/// and a read index both wrap; `size` disambiguates full from empty, since the two indices look
/// identical in both states.
#pragma once

#include <cstddef>
#include <optional>
#include <vector>

namespace ladder {

class RingBuffer {
public:
    /// A capacity of zero is refused: a ring that cannot hold anything would drop every write.
    explicit RingBuffer(std::size_t capacity);

    [[nodiscard]] bool empty() const noexcept { return size_ == 0; }
    [[nodiscard]] bool full() const noexcept { return size_ == slots_.size(); }
    [[nodiscard]] std::size_t size() const noexcept { return size_; }
    [[nodiscard]] std::size_t capacity() const noexcept { return slots_.size(); }

    /// Write `value`; if the buffer was full, return the oldest element it displaced.
    std::optional<int> push(int value) noexcept;

    /// Remove and return the oldest element, or `nullopt` if empty.
    std::optional<int> pop_front() noexcept;

    [[nodiscard]] std::optional<int> front() const noexcept;
    [[nodiscard]] std::optional<int> back() const noexcept;

    /// Read the element `index` positions from the front without removing it.
    [[nodiscard]] std::optional<int> get(std::size_t index) const noexcept;

private:
    std::vector<int> slots_;
    std::size_t head_ = 0;  // index of the oldest element
    std::size_t size_ = 0;  // live elements; the wrapped buffer's contents are not contiguous
};

}  // namespace ladder
