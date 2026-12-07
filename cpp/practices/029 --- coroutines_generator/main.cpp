/// @file
#include <cstdio>

#include "coroutines_generator.hpp"

int main() {
    std::printf("iota(5, 3):");
    for (int value : ladder::iota(5, 3)) {
        std::printf(" %d", value);
    }
    std::printf("\nfibonacci(7):");
    for (int value : ladder::fibonacci(7)) {
        std::printf(" %d", value);
    }
    std::printf("\n");
    return 0;
}
