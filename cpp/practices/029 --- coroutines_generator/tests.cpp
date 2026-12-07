/// @file
#include <vector>

#include <gtest/gtest.h>

#include "coroutines_generator.hpp"

namespace {

TEST(Coroutines, IotaYieldsTheSequence) {
    EXPECT_EQ(ladder::collect(ladder::iota(5, 3)), (std::vector<int>{5, 6, 7}));
}

TEST(Coroutines, FibonacciYieldsTheTerms) {
    EXPECT_EQ(ladder::collect(ladder::fibonacci(7)), (std::vector<int>{0, 1, 1, 2, 3, 5, 8}));
}

TEST(Coroutines, ZeroCountYieldsNothing) {
    EXPECT_TRUE(ladder::collect(ladder::iota(10, 0)).empty());
    EXPECT_TRUE(ladder::collect(ladder::fibonacci(0)).empty());
}

TEST(Coroutines, RangeForDrivesTheGeneratorDirectly) {
    int sum = 0;
    for (int value : ladder::iota(1, 4)) {  // 1 + 2 + 3 + 4
        sum += value;
    }
    EXPECT_EQ(sum, 10);
}

}  // namespace
