/// @file
#include "types_control_functions.hpp"

#include <charconv>
#include <system_error>

namespace ladder {

std::string_view describe(ParseError error) noexcept {
    switch (error) {
        case ParseError::Empty:
            return "empty input";
        case ParseError::NotANumber:
            return "not a number";
        case ParseError::OutOfRange:
            return "out of range";
    }
    return "unknown error";
}

std::expected<int, ParseError> parse_int(std::string_view text) noexcept {
    if (text.empty()) {
        return std::unexpected(ParseError::Empty);
    }
    int value = 0;
    const char* first = text.data();
    const char* last = text.data() + text.size();
    // why skip a leading '+': std::from_chars only understands '-', but callers expect "+8".
    if (*first == '+') {
        ++first;
    }
    const auto [end, error] = std::from_chars(first, last, value);
    if (error == std::errc::result_out_of_range) {
        return std::unexpected(ParseError::OutOfRange);
    }
    // why `end != last`: from_chars stops at the first non-digit; a clean parse consumes it all.
    if (error != std::errc{} || end != last) {
        return std::unexpected(ParseError::NotANumber);
    }
    return value;
}

int clamp(int value, int low, int high) noexcept {
    if (low > high) {
        return low;  // an empty range has no interior; pick the bound rather than invent one.
    }
    if (value < low) {
        return low;
    }
    if (value > high) {
        return high;
    }
    return value;
}

std::string_view sign_of(int value) noexcept {
    if (value < 0) {
        return "negative";
    }
    if (value > 0) {
        return "positive";
    }
    return "zero";
}

}  // namespace ladder
