/// @file
/// Concepts turn template requirements into named, checkable predicates: a constrained template
/// rejects the wrong types at the call site with a clear message, not a wall of instantiation noise.
#pragma once

#include <concepts>
#include <type_traits>

namespace ladder {

/// Arithmetic types only.
template <typename T>
concept Numeric = std::is_arithmetic_v<T>;

/// Types whose `a + b` produces something convertible back to the type.
template <typename T>
concept Addable = requires(T a, T b) {
    { a + b } -> std::convertible_to<T>;
};

/// Square, constrained to numeric types (a `std::string` argument would not compile).
template <Numeric T>
constexpr T square(T value) {
    return value * value;
}

/// Add two addable values (works for ints, doubles and std::string).
template <Addable T>
constexpr T add_together(T a, T b) {
    return a + b;
}

/// Integral-only predicate, constrained with a trailing requires-clause.
template <typename T>
    requires std::integral<T>
constexpr bool is_even(T value) {
    return value % 2 == 0;
}

/// Report concept satisfaction at compile time.
template <typename T>
constexpr const char* numeric_kind() {
    if constexpr (Numeric<T>) {
        return "numeric";
    } else {
        return "not-numeric";
    }
}

/// Non-template consumer to keep a translation unit exercising a constrained template.
[[nodiscard]] int square_int(int value);

}  // namespace ladder
