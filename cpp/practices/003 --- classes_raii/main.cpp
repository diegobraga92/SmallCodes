/// @file
#include <cstdio>
#include <utility>

#include "classes_raii.hpp"

int main() {
    {
        ladder::Buffer buffer(4);
        buffer[0] = 10;
        ladder::Buffer moved(std::move(buffer));
        std::printf("moved.size()=%zu moved[0]=%d live=%d\n", moved.size(), moved[0],
                    ladder::Buffer::live_count());
    }
    std::printf("after scope, live=%d\n", ladder::Buffer::live_count());
    return 0;
}
