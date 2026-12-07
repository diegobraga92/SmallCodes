/// @file
#include <cstdio>
#include <string>

#include "variant_optional_any.hpp"

int main() {
    ladder::Value number = 42;
    ladder::Value word = std::string("hi");
    std::printf("to_string(42) = %s\n", ladder::to_string(number).c_str());
    std::printf("to_string(hi) = %s\n", ladder::to_string(word).c_str());

    const std::optional<int> parsed = ladder::parse_positive("17");
    std::printf("parse_positive(17) succeeded = %s\n", parsed.has_value() ? "yes" : "no");
    return 0;
}
