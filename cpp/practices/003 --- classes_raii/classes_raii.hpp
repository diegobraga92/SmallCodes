/// @file
/// Classes and RAII: a move-only owning buffer whose destructor frees exactly once and whose
/// moves never leave two owners pointing at the same allocation.
#pragma once

#include <cstddef>

namespace ladder {

/// Owns a heap array of `int`.  Copy is deleted (two owners would double-free); move transfers
/// ownership and leaves the source empty but valid.
class Buffer {
public:
    explicit Buffer(std::size_t size);
    ~Buffer();

    Buffer(const Buffer&) = delete;
    Buffer& operator=(const Buffer&) = delete;
    Buffer(Buffer&& other) noexcept;
    Buffer& operator=(Buffer&& other) noexcept;

    [[nodiscard]] std::size_t size() const noexcept { return size_; }
    [[nodiscard]] int* data() noexcept { return data_; }
    [[nodiscard]] const int* data() const noexcept { return data_; }

    int& operator[](std::size_t index) noexcept { return data_[index]; }
    int operator[](std::size_t index) const noexcept { return data_[index]; }

    /// How many `Buffer` objects are alive right now (leak/double-free detector for tests).
    [[nodiscard]] static int live_count() noexcept { return live_; }

private:
    void release() noexcept;

    int* data_ = nullptr;
    std::size_t size_ = 0;
    static inline int live_ = 0;  // C++17 inline static: one counter across all TUs
};

}  // namespace ladder
