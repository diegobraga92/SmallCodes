/// @file
#include "variant_optional_any.hpp"

#include <charconv>
#include <sstream>
#include <system_error>
#include <type_traits>

namespace ladder {

std::string to_string(const Value& value) {
    return std::visit(
        [](const auto& item) -> std::string {
            using T = std::decay_t<decltype(item)>;
            if constexpr (std::is_same_v<T, std::monostate>) {
                return "empty";
            } else if constexpr (std::is_arithmetic_v<T>) {
                std::ostringstream out;
                out << item;
                return out.str();
            } else {
                return item;  // std::string
            }
        },
        value);
}

double as_number(const Value& value) {
    return std::visit(
        [](const auto& item) -> double {
            using T = std::decay_t<decltype(item)>;
            if constexpr (std::is_arithmetic_v<T>) {
                return static_cast<double>(item);
            } else {
                return 0.0;  // monostate or string have no numeric value
            }
        },
        value);
}

std::optional<int> parse_positive(std::string_view text) {
    if (text.empty()) {
        return std::nullopt;
    }
    int value = 0;
    const char* begin = text.data();
    const char* end_text = text.data() + text.size();
    const auto [end, error] = std::from_chars(begin, end_text, value);
    if (error != std::errc{} || end != end_text || value <= 0) {
        return std::nullopt;
    }
    return value;
}

std::string describe_any(const std::any& value) {
    if (!value.has_value()) {
        return "nothing";
    }
    if (value.type() == typeid(int)) {
        return "int:" + std::to_string(std::any_cast<int>(value));
    }
    if (value.type() == typeid(std::string)) {
        return "string:" + std::any_cast<const std::string&>(value);
    }
    return "unknown";
}

}  // namespace ladder
