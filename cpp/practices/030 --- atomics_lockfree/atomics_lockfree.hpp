/// @file
/// Data-race-free shared counters: `std::atomic` turns "read-modify-write" into one indivisible
/// operation, so parallel increments lose nothing without a mutex.
#pragma once

#include <atomic>
#include <cstddef>
#include <vector>

namespace ladder {

/// A thread-safe counter built on a single atomic integer.
class AtomicCounter {
public:
    void increment();
    void add(long delta);
    [[nodiscard]] long value() const;

private:
    std::atomic<long> value_{0};
};

/// Sum `values` using `thread_count` threads that accumulate into a shared atomic total.
[[nodiscard]] long parallel_sum(const std::vector<int>& values, std::size_t thread_count);

}  // namespace ladder
