/// @file
#include <cstdio>

#include "format_text.hpp"

int main() {
    std::printf("%s\n", ladder::format_receipt_row("apple", 2, 1.5).c_str());
    std::printf("%s\n", ladder::format_receipt_row("banana", 10, 0.75).c_str());
    std::printf("hex(255) = %s\n", ladder::format_hex(255).c_str());
    std::printf("[%s]\n", ladder::pad_center("hi", 9).c_str());
    return 0;
}
