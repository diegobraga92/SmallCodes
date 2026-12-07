/// @file
#include <thread>
#include <vector>

#include <gtest/gtest.h>

#include "atomics_lockfree.hpp"

namespace {

TEST(Atomics, CounterIsCorrectSingleThreaded) {
    ladder::AtomicCounter counter;
    for (int i = 0; i < 1000; ++i) {
        counter.increment();
    }
    EXPECT_EQ(counter.value(), 1000);

    counter.add(5);
    EXPECT_EQ(counter.value(), 1005);
}

TEST(Atomics, CounterLosesNothingAcrossThreads) {
    ladder::AtomicCounter counter;
    constexpr int kThreads = 8;
    constexpr int kPerThread = 10000;

    std::vector<std::thread> workers;
    for (int t = 0; t < kThreads; ++t) {
        workers.emplace_back([&counter]() {
            for (int i = 0; i < kPerThread; ++i) {
                counter.increment();
            }
        });
    }
    for (auto& worker : workers) {
        worker.join();
    }
    EXPECT_EQ(counter.value(), static_cast<long>(kThreads) * kPerThread);
}

TEST(Atomics, ParallelSumMatchesTheClosedForm) {
    std::vector<int> values;
    for (int i = 1; i <= 1000; ++i) {
        values.push_back(i);
    }
    const long expected = 1000L * 1001L / 2;

    EXPECT_EQ(ladder::parallel_sum(values, 1), expected);
    EXPECT_EQ(ladder::parallel_sum(values, 4), expected);
}

TEST(Atomics, ParallelSumHandlesEmptyInput) {
    EXPECT_EQ(ladder::parallel_sum({}, 4), 0);
}

}  // namespace
