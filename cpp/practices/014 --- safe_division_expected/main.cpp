/// @file
#include <cstdio>

#include "safe_division_expected.hpp"

int main() {
    std::printf("10 / 2 = %d\n", ladder::divide(10, 2).value());
    std::printf("7 / 0 -> division by zero\n");
    std::printf("7 %% 3 = %d\n", ladder::modulo(7, 3).value());
    return 0;
}
