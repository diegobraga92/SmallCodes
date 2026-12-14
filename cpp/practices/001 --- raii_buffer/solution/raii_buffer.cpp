/// @file
#include "raii_buffer.hpp"

#include <algorithm>
#include <utility>

namespace ladder {

// ---- Buffer: move-only ownership -----------------------------------------

Buffer::Buffer(std::size_t size) : data_(size ? new int[size]() : nullptr), size_(size) {
    ++live_;
}

Buffer::~Buffer() {
    release();
    --live_;
}

Buffer::Buffer(Buffer&& other) noexcept : data_(other.data_), size_(other.size_) {
    other.data_ = nullptr;
    other.size_ = 0;
    ++live_;  // the moved-to object is a new owner; the moved-from stays valid but empty
}

Buffer& Buffer::operator=(Buffer&& other) noexcept {
    if (this != &other) {
        release();  // free our current block first, exactly once
        data_ = other.data_;
        size_ = other.size_;
        other.data_ = nullptr;
        other.size_ = 0;
    }
    return *this;
}

void Buffer::release() noexcept {
    delete[] data_;  // delete[] nullptr is a no-op
    data_ = nullptr;
    size_ = 0;
}

// ---- TrackedBuffer: make copy/move costs observable -----------------------

int TrackedBuffer::copies_ = 0;
int TrackedBuffer::moves_ = 0;

TrackedBuffer::TrackedBuffer(std::size_t size) : size_(size), data_(size ? new int[size]{} : nullptr) {}

TrackedBuffer::TrackedBuffer(const TrackedBuffer& other)
    : size_(other.size_), data_(other.size_ ? new int[other.size_] : nullptr) {
    std::copy(other.data_, other.data_ + size_, data_);
    ++copies_;
}

TrackedBuffer::TrackedBuffer(TrackedBuffer&& other) noexcept
    : size_(other.size_), data_(other.data_) {
    other.size_ = 0;
    other.data_ = nullptr;
    ++moves_;
}

TrackedBuffer& TrackedBuffer::operator=(const TrackedBuffer& other) {
    if (this != &other) {
        TrackedBuffer copy(other);  // copy-and-swap; the copy ctor tallies this copy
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
    return TrackedBuffer{size};  // guaranteed copy elision
}

TrackedBuffer pass_through(TrackedBuffer buffer) {
    return buffer;  // moved out unless the compiler applies NRVO
}

}  // namespace ladder