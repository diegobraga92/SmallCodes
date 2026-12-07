/// @file
/// `std::format` replaces printf soup: values are type-checked, alignment and padding are part of
/// the format string, and the result is a `std::string` — no buffer sizing, no varargs.
#pragma once

#include <string>

namespace ladder {

/// A fixed-width table row: `name` left-aligned, `quantity` and `price` right-aligned.
[[nodiscard]] std::string format_receipt_row(const std::string& name, int quantity, double price);

/// Hex with `0x` prefix and zero padding to four digits (`255` -> `"0x00ff"`).
[[nodiscard]] std::string format_hex(int value);

/// Centre `text` in a field of `width` columns (extra space goes to the right).
[[nodiscard]] std::string pad_center(const std::string& text, int width);

}  // namespace ladder
