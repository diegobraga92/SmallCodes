/// @file
#include <cstdio>
#include <thread>
#include <vector>

#include "atomics_lockfree.hpp"

int main() {
    ladder::AtomicCounter counter;
    std::vector<std::thread> workers;
    for (int t = 0; t < 4; ++t) {
        workers.emplace_back([&counter]() {
            for (int i = 0; i < 100000; ++i) {
                counter.increment();
            }
        });
    }
    for (auto& worker : workers) {
        worker.join();
    }
    std::printf("counter = %ld (expected 400000)\n", counter.value());
    return 0;
}
