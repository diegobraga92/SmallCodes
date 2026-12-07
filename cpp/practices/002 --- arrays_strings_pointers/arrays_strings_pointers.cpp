/// @file
#include "arrays_strings_pointers.hpp"

#include <algorithm>

namespace ladder {

std::size_t count_byte(const char* data, std::size_t size, char needle) noexcept {
    std::size_t total = 0;
    // why a pointer walk, not `std::string`: the point of the item is the raw range.
    for (const char* cursor = data; cursor != data + size; ++cursor) {
        if (*cursor == needle) {
            ++total;
        }
    }
    return total;
}

void reverse_in_place(int* first, int* last) noexcept {
    // why `first < last`: two pointers converging; stops in the middle for both parities.
    while (first < last) {
        --last;
        if (first >= last) {
            break;
        }
        const int temporary = *first;
        *first = *last;
        *last = temporary;
        ++first;
    }
}

std::string join_ints(const int* data, std::size_t size, std::string_view separator) {
    std::string result;
    for (std::size_t index = 0; index < size; ++index) {
        if (index != 0) {
            result.append(separator);
        }
        result.append(std::to_string(data[index]));
    }
    return result;
}

}  // namespace ladder
