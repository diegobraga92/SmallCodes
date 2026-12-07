/// @file
#include "move_semantics_performance.hpp"

#include <algorithm>
#include <utility>

namespace ladder {

int TrackedBuffer::copies_ = 0;
int TrackedBuffer::moves_ = 0;

TrackedBuffer::TrackedBuffer(std::size_t size) : size_(size), data_(size ? new int[size]{} : nullptr) {}

TrackedBuffer::TrackedBuffer(const TrackedBuffer& other)
    : size_(other.size_), data_(other.size_ ? new int[other.size_] : nullptr) {
    // a copy owns its own allocation: deep copy the bytes, then record the cost.
    std::copy(other.data_, other.data_ + size_, data_);
    ++copies_;
}

TrackedBuffer::TrackedBuffer(TrackedBuffer&& other) noexcept
    : size_(other.size_), data_(other.data_) {
    // a move steals the pointer and leaves the source empty-but-valid.
    other.size_ = 0;
    other.data_ = nullptr;
    ++moves_;
}

TrackedBuffer& TrackedBuffer::operator=(const TrackedBuffer& other) {
    if (this != &other) {
        TrackedBuffer copy(other);  // copy-swap: the copy ctor already tallied this copy
        std::swap(size_, copy.size_);
        std::swap(data_, copy.data_);
    }
    return *this;
}

TrackedBuffer& TrackedBuffer::operator=(TrackedBuffer&& other) noexcept {
    if (this != &other) {
        delete[] data_;  // release our own buffer before stealing
        size_ = other.size_;
        data_ = other.data_;
        other.size_ = 0;
        other.data_ = nullptr;
        ++moves_;
    }
    return *this;
}

TrackedBuffer::~TrackedBuffer() { delete[] data_; }

int TrackedBuffer::copies() { return copies_; }
int TrackedBuffer::moves() { return moves_; }
void TrackedBuffer::reset_counters() {
    copies_ = 0;
    moves_ = 0;
}

TrackedBuffer make_buffer(std::size_t size) {
    return TrackedBuffer{size};  // guaranteed copy elision: no temporary is copied or moved
}

TrackedBuffer pass_through(TrackedBuffer buffer) {
    return buffer;  // return a named local: moved out unless the compiler applies NRVO
}

}  // namespace ladder
