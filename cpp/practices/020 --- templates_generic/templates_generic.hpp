/// @file
/// Writing code once for many types: a function template, a class template with CTAD, and a trait
/// class whose specialisations pick behaviour per type-shape.
#pragma once

#include <string_view>
#include <type_traits>

namespace ladder {

/// Constrain `value` to `[low, high]`, generic over any ordered type.
template <typename T>
constexpr T clamp_value(T value, T low, T high) {
    if (value < low) {
        return low;
    }
    if (value > high) {
        return high;
    }
    return value;
}

/// A simple pair; the deduction guide below lets `Pair(1, 2.5)` choose `Pair<double>`.
template <typename T>
struct Pair {
    T first;
    T second;

    [[nodiscard]] T sum() const { return first + second; }
};

template <typename A, typename B>
Pair(A, B) -> Pair<std::common_type_t<A, B>>;

/// Trait-like class showing partial specialisation: the primary template plus pointer and
/// reference specialisations.
template <typename T>
struct Kind {
    static constexpr std::string_view name = "value";
};

template <typename T>
struct Kind<T*> {
    static constexpr std::string_view name = "pointer";
};

template <typename T>
struct Kind<T&> {
    static constexpr std::string_view name = "reference";
};

/// Non-template consumer so the item still has a translation unit.
[[nodiscard]] int clamp_to_percent(int value);

}  // namespace ladder
