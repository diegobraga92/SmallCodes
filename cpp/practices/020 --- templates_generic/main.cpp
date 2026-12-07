/// @file
#include <cstdio>

#include "templates_generic.hpp"

int main() {
    std::printf("clamp(150, 0, 100) = %d\n", ladder::clamp_to_percent(150));

    const auto pair = ladder::Pair(1, 2.5);  // CTAD deduces Pair<double>
    std::printf("Pair(1, 2.5).sum() = %.2f\n", pair.sum());
    return 0;
}
