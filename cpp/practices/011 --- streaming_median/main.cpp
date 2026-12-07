/// @file
#include <cstdio>

#include "streaming_median.hpp"

int main() {
    ladder::StreamingMedian m;
    for (int v : {10, 2, 9, -5}) {
        m.add(v);
        std::printf("after adding %d, median = %.1f\n", v, m.median());
    }
    return 0;
}
