/// @file
#include <cstdio>

#include "task_engine.hpp"

int main() {
    ladder::TaskEngine engine;
    engine.add(1, 10, [] { return 100; });
    engine.add(2, 20, [] { return 200; });
    engine.add(3, 5, [] { return 300; });

    const std::vector<int> order = engine.run();
    std::printf("sequential order:");
    for (int id : order) {
        std::printf(" %d", id);
    }
    std::printf("\n");

    const std::map<int, int> parallel = engine.run_parallel(2);
    long sum = 0;
    for (const auto& [id, value] : parallel) {
        sum += value;
    }
    std::printf("parallel task count = %zu, result sum = %ld\n", parallel.size(), sum);
    return 0;
}
