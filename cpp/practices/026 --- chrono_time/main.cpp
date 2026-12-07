/// @file
#include <cstdio>

#include "chrono_time.hpp"

int main() {
    const auto total = ladder::parse_duration("03:45");
    std::printf("03:45 = %lld seconds\n", static_cast<long long>(total.count()));
    std::printf("90s formats as %s\n",
                ladder::format_duration(std::chrono::seconds{90}).c_str());

    ladder::Stopwatch watch;
    volatile long sink = 0;
    for (long i = 0; i < 1'000'000; ++i) {
        sink = sink + i;
    }
    std::printf("loop took %lld ms\n", static_cast<long long>(watch.elapsed().count()));
    return 0;
}
