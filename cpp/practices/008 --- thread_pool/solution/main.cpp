/// @file
#include <cstdio>
#include <vector>

#include "thread_pool.hpp"

int main() {
    ladder::ThreadPool pool(4);
    std::vector<std::future<int>> futures;
    for (int i = 1; i <= 5; ++i) {
        futures.push_back(pool.submit([i] { return i * i; }));
    }
    long long total = 0;
    for (auto& future : futures) {
        total += future.get();
    }
    std::printf("sum of squares 1..5 = %lld\n", total);
    return 0;
}
