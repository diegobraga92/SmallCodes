/// @file
/// Text handling without copies: `std::string_view` gives you a window onto existing characters,
/// so trimming and splitting allocate nothing until you actually need an owned string.
#pragma once

#include <string>
#include <string_view>
#include <vector>

namespace ladder {

/// Trim ASCII whitespace from both ends (returns a view into the same buffer).
[[nodiscard]] std::string_view trim(std::string_view text);

/// Split on a single character, keeping empty fields (`"a,,c"` -> `{"a", "", "c"}`).
[[nodiscard]] std::vector<std::string_view> split(std::string_view text, char delimiter);

/// Whether `text` begins with `prefix`.
[[nodiscard]] bool starts_with(std::string_view text, std::string_view prefix);

/// An owned, upper-cased copy (the one place where we must allocate).
[[nodiscard]] std::string to_upper(std::string_view text);

}  // namespace ladder
