/// @file
/// Demo for item 001.  Behaviour is specified by tests.cpp.
#include <cstdio>

#include "types_control_functions.hpp"

int main() {
    for (const char* text : {"42", "12x", "", "99999999999999999999"}) {
        const auto parsed = ladder::parse_int(text);
        if (parsed) {
            std::printf("parse_int(%s) = %d\n", text, *parsed);
        } else {
            std::printf("parse_int(%s) failed: %s\n", text,
                        ladder::describe(parsed.error()).data());
        }
    }
    std::printf("clamp(99, 0, 10) = %d\n", ladder::clamp(99, 0, 10));
    return 0;
}
