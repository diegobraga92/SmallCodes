/// @file
#include "safe_division_expected.hpp"

#include <limits>

namespace ladder {
namespace {

// why a helper: INT_MIN / -1 and INT_MIN % -1 are the only signed int operations that overflow;
// both are undefined behaviour in plain C++, so we detect and report them instead of writing them.
bool overflows(int numerator, int denominator) noexcept {
    return numerator == std::numeric_limits<int>::min() && denominator == -1;
}

}  // namespace

std::expected<int, DivError> divide(int numerator, int denominator) noexcept {
    if (denominator == 0) {
        return std::unexpected(DivError::DivisionByZero);
    }
    if (overflows(numerator, denominator)) {
        return std::unexpected(DivError::Overflow);
    }
    return numerator / denominator;
}

std::expected<int, DivError> modulo(int numerator, int denominator) noexcept {
    if (denominator == 0) {
        return std::unexpected(DivError::DivisionByZero);
    }
    if (overflows(numerator, denominator)) {
        return std::unexpected(DivError::Overflow);
    }
    return numerator % denominator;
}

}  // namespace ladder
