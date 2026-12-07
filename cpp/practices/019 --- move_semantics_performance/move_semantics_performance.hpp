/// @file
/// Move semantics in practice: a buffer that tallies every copy and every move, so the difference
/// between "duplicate the bytes" and "steal the pointer" is observable, not theoretical.
#pragma once

#include <cstddef>

namespace ladder {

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

/// Return by value: C++17 guarantees this constructs the result in place (no copy, no move).
[[nodiscard]] TrackedBuffer make_buffer(std::size_t size);

/// Take by value and return: an lvalue argument is moved in, the return is moved out (or elided).
[[nodiscard]] TrackedBuffer pass_through(TrackedBuffer buffer);

}  // namespace ladder
