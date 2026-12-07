/// @file
#include <cstdio>
#include <vector>

#include "stl_algorithms.hpp"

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
    const std::vector<int> data{1, 2, 3, 4, 5, 6};
    print("evens", ladder::keep_evens(data));
    print("squared", ladder::squared(data));
    print("descending", ladder::sorted_desc(data));
    std::printf("sum = %lld, count>3 = %zu\n", ladder::sum(data), ladder::count_above(data, 3));
    return 0;
}
