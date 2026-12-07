/// @file
#include "ranges_views.hpp"

#include <algorithm>
#include <iterator>
#include <ranges>

namespace ladder {

std::vector<int> evens_squared_under(const std::vector<int>& values, int limit) {
    // why not const: filter_view caches begin(), so a const view is not a range.
    auto pipeline = values | std::views::filter([](int value) { return value % 2 == 0; }) |
                          std::views::transform([](int value) { return value * value; }) |
                          std::views::take_while([limit](int square) { return square < limit; });

    std::vector<int> out;
    std::ranges::copy(pipeline, std::back_inserter(out));
    return out;
}

int sum_positive(const std::vector<int>& values) {
    int total = 0;
    for (int value : values | std::views::filter([](int item) { return item > 0; })) {
        total += value;
    }
    return total;
}

std::vector<int> first_n(const std::vector<int>& values, std::size_t n) {
    std::vector<int> out;
    std::ranges::copy(values | std::views::take(static_cast<std::ptrdiff_t>(n)),
                      std::back_inserter(out));
    return out;
}

}  // namespace ladder
