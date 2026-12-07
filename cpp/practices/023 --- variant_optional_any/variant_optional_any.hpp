/// @file
/// The sum/optional/any trio: a `std::variant` visited with `std::visit`, a `std::optional` that
/// models "maybe a value", and `std::any` for genuinely-open types.
#pragma once

#include <any>
#include <optional>
#include <string>
#include <string_view>
#include <variant>

namespace ladder {

/// A value that is either empty, an int, a double, or a string.
using Value = std::variant<std::monostate, int, double, std::string>;

/// Render any alternative as text (demonstrates `std::visit`).
[[nodiscard]] std::string to_string(const Value& value);

/// The numeric view: int/double become a double, everything else is 0.0.
[[nodiscard]] double as_number(const Value& value);

/// Parse a strictly positive integer, or `nullopt` (empty, zero, negative, trailing junk).
[[nodiscard]] std::optional<int> parse_positive(std::string_view text);

/// Describe an `std::any`, reporting its dynamic type.
[[nodiscard]] std::string describe_any(const std::any& value);

}  // namespace ladder
