/// @file
#include <cstdio>
#include <utility>

#include "raii_buffer.hpp"

int main() {
    ladder::Buffer buffer(4);
    buffer[0] = 42;
    ladder::Buffer moved(std::move(buffer));
    std::printf("moved buffer size=%zu first=%d (source size=%zu)\n", moved.size(), moved[0],
                buffer.size());

    ladder::TrackedBuffer::reset_counters();
    auto tracked = ladder::make_buffer(8);
    auto copy = tracked;
    auto moved_tracked = std::move(copy);
    std::printf("tracked size=%zu copies=%d moves=%d\n", moved_tracked.size(),
                ladder::TrackedBuffer::copies(), ladder::TrackedBuffer::moves());
    return 0;
}