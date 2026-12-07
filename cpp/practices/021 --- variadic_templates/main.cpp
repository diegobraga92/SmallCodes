/// @file
#include <cstdio>

#include "variadic_templates.hpp"

int main() {
    std::printf("sum_all(1, 2, 3, 4) = %d\n", ladder::sum_all(1, 2, 3, 4));
    std::printf("count_args(1, 2, 3) = %zu\n", ladder::count_args(1, 2, 3));
    std::printf("join(\"-\", 1, 2, 3) = %s\n", ladder::join("-", 1, 2, 3).c_str());
    return 0;
}
