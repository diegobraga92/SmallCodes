/// @file
#include "atomics_lockfree.hpp"

#include <algorithm>
#include <thread>

namespace ladder {

void AtomicCounter::increment() { value_.fetch_add(1, std::memory_order_relaxed); }

void AtomicCounter::add(long delta) { value_.fetch_add(delta, std::memory_order_relaxed); }

long AtomicCounter::value() const { return value_.load(std::memory_order_relaxed); }

long parallel_sum(const std::vector<int>& values, std::size_t thread_count) {
    if (thread_count == 0) {
        thread_count = 1;
    }
    if (values.empty()) {
        return 0;
    }

    std::atomic<long> total{0};
    std::vector<std::thread> workers;
    const std::size_t chunk = (values.size() + thread_count - 1) / thread_count;

    for (std::size_t t = 0; t < thread_count; ++t) {
        const std::size_t begin = t * chunk;
        if (begin >= values.size()) {
            break;
        }
        const std::size_t end = std::min(begin + chunk, values.size());
        workers.emplace_back([&values, &total, begin, end]() {
            long local = 0;  // sum privately, then one atomic add: less contention
            for (std::size_t i = begin; i < end; ++i) {
                local += values[i];
            }
            total.fetch_add(local, std::memory_order_relaxed);
        });
    }
    for (auto& worker : workers) {
        worker.join();
    }
    return total.load(std::memory_order_relaxed);
}

}  // namespace ladder
