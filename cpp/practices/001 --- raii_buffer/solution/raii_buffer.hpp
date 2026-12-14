/// @file
/// RAII and move semantics: owning heap buffers where destruction frees exactly
/// once, moves steal ownership instead of copying, and copy/move counts are observable.
#pragma once

#include <cstddef>

namespace ladder {

/// Move-only owning array. Copy is deleted (two owners would double-free);
/// move transfers ownership and leaves the source empty but valid.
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

    /// How many `Buffer` objects are alive right now (leak/double-free detector).
    [[nodiscard]] static int live_count() noexcept { return live_; }

private:
    void release() noexcept;

    int* data_ = nullptr;
    std::size_t size_ = 0;
    static inline int live_ = 0;  // C++17 inline static: one counter across all TUs
};

/// A heap-owning buffer instrumented with process-wide copy/move counters.
class TrackedBuffer {
public:
    explicit TrackedBuffer(std::size_t size);
    TrackedBuffer(const TrackedBuffer& other);
    TrackedBuffer(TrackedBuffer&& other) noexcept;
    TrackedBuffer& operator=(const TrackedBuffer& other);
    TrackedBuffer& operator=(TrackedBuffer&& other) noexcept;
    ~TrackedBuffer();

    [[nodiscard]] std::size_t size() const { return size_; }

    static int copies();
    static int moves();
    static void reset_counters();

private:
    std::size_t size_ = 0;
    int* data_ = nullptr;
    static int copies_;
    static int moves_;
};

/// Return by value: C++17 guarantees in-place construction (no copy, no move).
[[nodiscard]] TrackedBuffer make_buffer(std::size_t size);

/// Take by value and return: an lvalue argument is moved in, the return moved out (or elided).
[[nodiscard]] TrackedBuffer pass_through(TrackedBuffer buffer);

}  // namespace ladder