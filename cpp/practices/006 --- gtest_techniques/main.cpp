/// @file
#include <cstdio>

#include "gtest_techniques.hpp"

int main() {
    const std::vector<int> values{2, 4, 6};
    std::printf("sum = %d, mean = %.2f\n", ladder::sum(values), ladder::mean(values));
    std::printf("is_even(7) = %s\n", ladder::is_even(7) ? "true" : "false");
    return 0;
}
