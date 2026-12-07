/// @file
#include <cstdio>

#include "string_view_text.hpp"

int main() {
    const char* line = "  alpha, beta ,gamma ";
    const auto parts = ladder::split(ladder::trim(line), ',');
    for (const std::string_view part : parts) {
        std::printf("[%.*s]\n", static_cast<int>(part.size()), part.data());
    }
    std::printf("upper: %s\n", ladder::to_upper("hello").c_str());
    return 0;
}
