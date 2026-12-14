/// @file
/// Generic, iterator-based binary search: `lower_bound` returns the first position whose element
/// is not less than the probe, without assuming the element type equals the probe type.  `contains`
/// answers "is it there?" without the off-by-one that a rescan would introduce.
#pragma once

#include <iterator>
#include <vector>

namespace ladder {

/// First iterator in `[first, last)` for which `comp(*it, value)` is false, given the range is
/// partitioned with respect to `value`.  Classic three-parameter shape, `std::advance` based.
template <class It, class T, class Compare>
It lower_bound(It first, It last, const T& value, Compare comp) {
    auto count = std::distance(first, last);
    while (count > 0) {
        const auto step = count / 2;
        It it = first;
        std::advance(it, step);
        if (comp(*it, value)) {
            first = ++it;
            count -= step + 1;
        } else {
            count = step;
        }
    }
    return first;
}

/// `lower_bound` with the natural `<` ordering.
template <class It, class T>
It lower_bound(It first, It last, const T& value) {
    // qualify with `ladder::` so ADL cannot also pull in `std::lower_bound`.
    return ladder::lower_bound(first, last, value,
                               [](const auto& a, const auto& b) { return a < b; });
}

/// Whether `value` is present in the already-sorted vector — a search, never a rescan.
[[nodiscard]] bool contains(const std::vector<int>& sorted, int value) noexcept;

}  // namespace ladder
