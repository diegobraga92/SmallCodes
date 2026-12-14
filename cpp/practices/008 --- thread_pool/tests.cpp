/// @file
#include <atomic>
#include <stdexcept>
#include <vector>

#include <gtest/gtest.h>

#include "thread_pool.hpp"

namespace {

TEST(ThreadPool, SubmitReturnsResultThroughFuture) {
    ladder::ThreadPool pool(2);
    auto future = pool.submit([] { return 21 * 2; });
    EXPECT_EQ(future.get(), 42);
}

TEST(ThreadPool, CapturesArgumentsByValue) {
    ladder::ThreadPool pool(2);
    std::vector<std::future<int>> futures;
    for (int i = 1; i <= 5; ++i) {
        futures.push_back(pool.submit([i] { return i * i; }));
    }
    long long total = 0;
    for (auto& future : futures) {
        total += future.get();
    }
    EXPECT_EQ(total, 1 + 4 + 9 + 16 + 25);
}

TEST(ThreadPool, ThrowingTaskDeliversExceptionToFuture) {
    ladder::ThreadPool pool(1);
    auto future = pool.submit([]() -> int { throw std::runtime_error("boom"); });
    EXPECT_THROW(future.get(), std::runtime_error);
}

TEST(ThreadPool, RunsManyTasksAcrossWorkers) {
    ladder::ThreadPool pool(4);
    std::atomic<int> counter{0};
    constexpr int kTasks = 200;
    std::vector<std::future<void>> futures;
    futures.reserve(kTasks);
    for (int i = 0; i < kTasks; ++i) {
        futures.push_back(pool.submit([&counter] { counter.fetch_add(1, std::memory_order_relaxed); }));
    }
    for (auto& future : futures) {
        future.get();
    }
    EXPECT_EQ(counter.load(), kTasks);
}

TEST(ThreadPool, SubmitAfterStopThrows) {
    ladder::ThreadPool pool(2);
    pool.stop();
    EXPECT_THROW(pool.submit([] { return 1; }), std::runtime_error);
}

}  // namespace
