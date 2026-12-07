/// @file
#include <cstdio>
#include <utility>

#include "move_semantics_performance.hpp"

int main() {
    ladder::TrackedBuffer::reset_counters();

    ladder::TrackedBuffer original(1024);
    ladder::TrackedBuffer moved(std::move(original));

    std::printf("after move: dest size = %zu, source size = %zu\n", moved.size(), original.size());
    std::printf("moves = %d, copies = %d\n", ladder::TrackedBuffer::moves(),
                ladder::TrackedBuffer::copies());
    return 0;
}
