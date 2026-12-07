/// @file
#include "format_text.hpp"

#include <format>

namespace ladder {

std::string format_receipt_row(const std::string& name, int quantity, double price) {
    return std::format("{:<6}|{:>3}|{:>6.2f}", name, quantity, price);
}

std::string format_hex(int value) { return std::format("{:#06x}", value); }

std::string pad_center(const std::string& text, int width) {
    return std::format("{:^{}}", text, width);
}

}  // namespace ladder
