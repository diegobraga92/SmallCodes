/// @file
#include <cstdio>

#include "ring_buffer.hpp"

int main() {
    ladder::RingBuffer buffer(3);
    for (int v : {1, 2, 3}) {
        buffer.push(v);
    }
    if (const auto displaced = buffer.push(4)) {
        std::printf("pushing 4 over a full buffer displaced %d\n", *displaced);
    }
    while (const auto value = buffer.pop_front()) {
        std::printf("pop %d\n", *value);
    }
    return 0;
}
