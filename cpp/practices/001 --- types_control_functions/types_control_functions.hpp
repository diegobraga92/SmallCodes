/// @file
/// Types, control flow and functions: parse, clamp and classify integers while returning
/// failures as values (`std::expected`) instead of sentinels or exceptions.
#pragma once

#include <expected>
#include <string_view>

namespace ladder {

/// Why a piece of text could not be parsed as an `int`.
enum class ParseError {
    Empty,
    NotANumber,
    OutOfRange,
};

/// A human-readable reason, for logs and error messages.
[[nodiscard]] std::string_view describe(ParseError error) noexcept;

/// Parse a whole `string_view` as an `int`.  Trailing characters are an error, so `"12x"` is
/// not silently read as `12`.  `std::from_chars` does the digit work without locale surprises.
[[nodiscard]] std::expected<int, ParseError> parse_int(std::string_view text) noexcept;

/// Clamp `value` into `[low, high]`.  If `low > high` the empty range clamps to `low`.
[[nodiscard]] int clamp(int value, int low, int high) noexcept;

/// Classify an integer as negative, zero or positive (control-flow exercise, exhaustive).
[[nodiscard]] std::string_view sign_of(int value) noexcept;

}  // namespace ladder
