/// @file
/// Compile time is a free test run: `constexpr` functions are evaluated by the compiler so
/// `static_assert` can prove properties before the program ever executes.
#pragma once

#include <string_view>
#include <type_traits>
#include <vector>

namespace ladder {

constexpr int factorial(int n) { return n <= 1 ? 1 : n * factorial(n - 1); }

constexpr int fibonacci(int n) { return n < 2 ? n : fibonacci(n - 1) + fibonacci(n - 2); }

constexpr bool is_prime(int n) {
    if (n < 2) {
        return false;
    }
    for (int divisor = 2; divisor * divisor <= n; ++divisor) {
        if (n % divisor == 0) {
            return false;
        }
    }
    return true;
}

/// Classify a type at compile time with `if constexpr`: only the matching branch is instantiated.
template <class T>
constexpr std::string_view category() {
    if constexpr (std::is_integral_v<T>) {
        return "integral";
    } else if constexpr (std::is_floating_point_v<T>) {
        return "floating";
    } else {
        return "other";
    }
}

/// Runtime consumer of the compile-time predicate, so this item still has a translation unit.
[[nodiscard]] std::vector<int> primes_up_to(int limit);

// why static_assert here: a regression in any of these breaks the build, not a later test run.
static_assert(factorial(5) == 120, "factorial is wrong at compile time");
static_assert(fibonacci(10) == 55, "fibonacci is wrong at compile time");
static_assert(is_prime(97) && !is_prime(100), "primality is wrong at compile time");

}  // namespace ladder
