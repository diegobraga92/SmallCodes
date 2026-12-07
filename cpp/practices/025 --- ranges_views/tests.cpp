/// @file
#include <vector>

#include <gtest/gtest.h>

#include "ranges_views.hpp"

namespace {

TEST(Ranges, FilterTransformTakeWhileCompose) {
    // evens of {1..10} -> {2,4,6,8,10}; squares -> {4,16,36,64,100}; <50 -> {4,16,36}
    EXPECT_EQ(ladder::evens_squared_under({1, 2, 3, 4, 5, 6, 7, 8, 9, 10}, 50),
              (std::vector<int>{4, 16, 36}));
}

TEST(Ranges, TakeWhileStopsAtTheFirstFailure) {
    // squares: 4,16,36,64... take_while < 40 stops at 64, so {4,16,36}
    EXPECT_EQ(ladder::evens_squared_under({2, 4, 6, 8}, 40), (std::vector<int>{4, 16, 36}));
}

TEST(Ranges, SumPositiveIgnoresNonPositive) {
    EXPECT_EQ(ladder::sum_positive({-3, 4, 0, 5, -1, 2}), 11);
    EXPECT_EQ(ladder::sum_positive({-1, -2}), 0);
}

TEST(Ranges, FirstNClampsToSize) {
    EXPECT_EQ(ladder::first_n({1, 2, 3}, 2), (std::vector<int>{1, 2}));
    EXPECT_EQ(ladder::first_n({1, 2, 3}, 10), (std::vector<int>{1, 2, 3}));
    EXPECT_TRUE(ladder::first_n({1, 2, 3}, 0).empty());
}

}  // namespace
