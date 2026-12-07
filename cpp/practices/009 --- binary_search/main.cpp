/// @file
#include <cstdio>
#include <vector>

#include "binary_search.hpp"

int main() {
    const std::vector<int> data{1, 3, 3, 5, 8};
    for (int probe : {3, 4, 9}) {
        const auto position = ladder::lower_bound(data.begin(), data.end(), probe) - data.begin();
        std::printf("lower_bound(%d) at index %td; present=%s\n", probe, position,
                    ladder::contains(data, probe) ? "yes" : "no");
    }
    return 0;
}
