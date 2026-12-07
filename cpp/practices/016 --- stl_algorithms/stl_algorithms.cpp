/// @file
#include "stl_algorithms.hpp"

#include <algorithm>
#include <functional>
#include <iterator>
#include <numeric>

namespace ladder {

std::vector<int> keep_evens(const std::vector<int>& values) {
    std::vector<int> out;
    std::copy_if(values.begin(), values.end(), std::back_inserter(out),
                 [](int value) { return value % 2 == 0; });
    return out;
}

std::vector<int> squared(const std::vector<int>& values) {
    std::vector<int> out(values.size());
    // why size the output first: transform writes through the iterator, it does not grow it.
    std::transform(values.begin(), values.end(), out.begin(),
                   [](int value) { return value * value; });
    return out;
}

long long sum(const std::vector<int>& values) {
    return std::accumulate(values.begin(), values.end(), 0LL);
}

std::vector<int> sorted_desc(std::vector<int> values) {
    std::sort(values.begin(), values.end(), std::greater<>{});
    return values;
}

std::size_t count_above(const std::vector<int>& values, int threshold) {
    const auto count = std::count_if(values.begin(), values.end(),
                                     [threshold](int value) { return value > threshold; });
    return static_cast<std::size_t>(count);
}

}  // namespace ladder
