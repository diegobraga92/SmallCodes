/// @file
#include "classes_raii.hpp"

#include <utility>

namespace ladder {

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
        release();  // free our current block first, exactly once; object count is unchanged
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

}  // namespace ladder
