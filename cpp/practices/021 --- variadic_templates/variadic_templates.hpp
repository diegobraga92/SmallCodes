/// @file
/// Variadic templates and fold expressions: one function body that accepts any number of
/// arguments, with the folding done by the compiler.
#pragma once

#include <cstddef>
#include <sstream>
#include <string>

namespace ladder {

/// Sum any number of addable values; the empty pack sums to 0.
template <typename... Ts>
constexpr auto sum_all(Ts... values) {
    return (values + ... + 0);
}

/// Number of arguments, computed from the pack size.
template <typename... Ts>
constexpr std::size_t count_args(Ts...) {
    return sizeof...(Ts);
}

/// Join values with `separator`; works for any streamable types.
template <typename... Ts>
std::string join(const std::string& separator, const Ts&... parts) {
    std::ostringstream out;
    [[maybe_unused]] bool first = true;
    // a comma fold: run the stream insertion once per element, prefixing all but the first.
    ((out << (first ? "" : separator) << parts, first = false), ...);
    return out.str();
}

/// Non-template consumer to keep a translation unit that exercises the templates.
[[nodiscard]] int sum_three(int a, int b, int c);

}  // namespace ladder
