/// @file
#include <cstdio>

#include "compilation.hpp"

int main() {
    std::printf("tripled(4) = %d\n", ladder::tripled(4));
    ladder::g_calls = 0;
    std::printf("accumulate(1) = %d (g_calls=%d)\n", ladder::accumulate(1), ladder::g_calls);
    std::printf("compiled_features() = %d\n", ladder::compiled_features());
    return 0;
}
