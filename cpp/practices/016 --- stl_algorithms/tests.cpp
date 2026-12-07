/// @file
#include <vector>

#include <gtest/gtest.h>

#include "stl_algorithms.hpp"

namespace {

TEST(StlAlgorithms, KeepEvensPreservesOrder) {
    EXPECT_EQ(ladder::keep_evens({1, 2, 3, 4, 5, 6}), (std::vector<int>{2, 4, 6}));
    EXPECT_TRUE(ladder::keep_evens({1, 3, 5}).empty());
}

TEST(StlAlgorithms, SquaredMapsEveryElement) {
    EXPECT_EQ(ladder::squared({1, 2, 3}), (std::vector<int>{1, 4, 9}));
    EXPECT_TRUE(ladder::squared({}).empty());
}

TEST(StlAlgorithms, SumUsesWideAccumulator) {
    EXPECT_EQ(ladder::sum({10, 20, 30}), 60);
    EXPECT_EQ(ladder::sum({}), 0);
}

TEST(StlAlgorithms, SortedDescDoesNotMutateTheCaller) {
    std::vector<int> input{3, 1, 2};
    EXPECT_EQ(ladder::sorted_desc(input), (std::vector<int>{3, 2, 1}));
    EXPECT_EQ(input, (std::vector<int>{3, 1, 2}));  // passed by value, original untouched
}

TEST(StlAlgorithms, CountAboveIsStrict) {
    EXPECT_EQ(ladder::count_above({1, 5, 9, 5}, 5), 1);  // strictly greater than 5
    EXPECT_EQ(ladder::count_above({1, 2, 3}, 0), 3);
}

}  // namespace
