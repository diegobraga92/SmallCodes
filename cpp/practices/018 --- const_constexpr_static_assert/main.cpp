/// @file
#include <cstdio>

#include "const_constexpr_static_assert.hpp"

int main() {
    std::printf("5! = %d\n", ladder::factorial(5));
    std::printf("fib(10) = %d\n", ladder::fibonacci(10));
    std::printf("primes <= 20:");
    for (int prime : ladder::primes_up_to(20)) {
        std::printf(" %d", prime);
    }
    std::printf("\n");
    return 0;
}
