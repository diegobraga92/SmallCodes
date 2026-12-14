/// @file
#include "binary_search.hpp"

namespace ladder {

bool contains(const std::vector<int>& sorted, int value) noexcept {
    const auto it = ladder::lower_bound(sorted.begin(), sorted.end(), value);
    // why check *it == value: lower_bound points at the first element >= value; it is a hit only
    // if that element is exactly value (and the iterator is not the end).
    return it != sorted.end() && *it == value;
}

}  // namespace ladder
