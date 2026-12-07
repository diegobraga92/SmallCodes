/// @file
/// Arrays, strings and pointers: traverse raw storage by pointer + length without ever reading
/// past the end.  Every function takes an explicit extent so no call relies on a sentinel.
#pragma once

#include <cstddef>
#include <string>
#include <string_view>

namespace ladder {

/// Count occurrences of `needle` in `data[0, size)`.  `data` may be null only when `size == 0`.
[[nodiscard]] std::size_t count_byte(const char* data, std::size_t size, char needle) noexcept;

/// Reverse `[first, last)` in place.  Both pointers address the same array; `first <= last`.
void reverse_in_place(int* first, int* last) noexcept;

/// Join `size` integers from `data` with `separator` between them.
[[nodiscard]] std::string join_ints(const int* data, std::size_t size, std::string_view separator);

}  // namespace ladder
