/// @file
#include <cstdio>
#include <vector>

#include "ranges_views.hpp"

namespace {

void print(const char* label, const std::vector<int>& values) {
    std::printf("%s:", label);
    for (int value : values) {
        std::printf(" %d", value);
    }
    std::printf("\n");
}

}  // namespace

int main() {
    const std::vector<int> data{1, 2, 3, 4, 5, 6, 7, 8, 9, 10};
    print("evens^2 < 50", ladder::evens_squared_under(data, 50));
    print("first 3", ladder::first_n(data, 3));
    std::printf("sum positive = %d\n", ladder::sum_positive({-3, 4, 5}));
    return 0;
}
