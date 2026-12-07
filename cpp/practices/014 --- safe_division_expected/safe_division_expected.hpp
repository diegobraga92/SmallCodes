/// @file
/// Integer division that reports failure as a value: `std::expected` makes the "cannot divide"
/// case impossible to ignore and impossible to confuse with a valid result.
#pragma once

#include <expected>

namespace ladder {

/// Why a division or modulo could not be performed.
enum class DivError {
    DivisionByZero,
    Overflow,  // the one signed case that overflows an int: INT_MIN / -1
};

/// `numerator / denominator`, or the reason it failed.  Never throws, never traps.
[[nodiscard]] std::expected<int, DivError> divide(int numerator, int denominator) noexcept;

/// `numerator % denominator`, or the reason it failed.
[[nodiscard]] std::expected<int, DivError> modulo(int numerator, int denominator) noexcept;

}  // namespace ladder
