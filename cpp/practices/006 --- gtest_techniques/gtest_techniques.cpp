/// @file
#include "gtest_techniques.hpp"

#include <numeric>
#include <stdexcept>

namespace ladder {

int sum(const std::vector<int>& values) noexcept {
    return std::accumulate(values.begin(), values.end(), 0);
}

double mean(const std::vector<int>& values) {
    if (values.empty()) {
        throw std::invalid_argument("mean of empty vector");
    }
    return static_cast<double>(sum(values)) / static_cast<double>(values.size());
}

bool is_even(int value) noexcept { return value % 2 == 0; }

}  // namespace ladder
