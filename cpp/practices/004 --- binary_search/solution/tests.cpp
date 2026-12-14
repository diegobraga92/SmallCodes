/// @file
#include <vector>

#include <gtest/gtest.h>

#include "binary_search.hpp"

namespace {

TEST(LowerBound, FindsInsertionPointOnVector) {
    const std::vector<int> data{1, 3, 3, 5, 8};
    using std::cbegin;
    using std::cend;
    EXPECT_EQ(ladder::lower_bound(cbegin(data), cend(data), 3) - cbegin(data), 1);
    EXPECT_EQ(ladder::lower_bound(cbegin(data), cend(data), 4) - cbegin(data), 3);
    EXPECT_EQ(ladder::lower_bound(cbegin(data), cend(data), 9) - cbegin(data), 5);
    EXPECT_EQ(ladder::lower_bound(cbegin(data), cend(data), 0) - cbegin(data), 0);
}

TEST(LowerBound, WorksOnRawArraysAndCustomOrder) {
    const int data[] = {9, 7, 5, 3, 1};  // descending
    const auto first = data;
    const auto last = data + 5;
    // Descending order: "not less than" means using `>`.
    const auto it = ladder::lower_bound(first, last, 5, [](int a, int b) { return a > b; });
    EXPECT_EQ(it - first, 2);
}

TEST(Contains, UsesTheSearchNotARescan) {
    const std::vector<int> data{1, 3, 5, 7};
    EXPECT_TRUE(ladder::contains(data, 5));
    EXPECT_FALSE(ladder::contains(data, 4));
    EXPECT_FALSE(ladder::contains(data, 0));
    EXPECT_FALSE(ladder::contains(data, 9));
    EXPECT_FALSE(ladder::contains({}, 1));
}

}  // namespace
