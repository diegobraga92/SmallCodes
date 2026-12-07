/// @file
#include <string>

#include <gtest/gtest.h>

#include "variadic_templates.hpp"

namespace {

TEST(Variadic, SumAllFoldsOverThePack) {
    EXPECT_EQ(ladder::sum_all(1, 2, 3, 4), 10);
    EXPECT_EQ(ladder::sum_all(42), 42);
    EXPECT_EQ(ladder::sum_all(), 0);  // empty pack
    EXPECT_DOUBLE_EQ(ladder::sum_all(1, 2.5), 3.5);
}

TEST(Variadic, CountArgsUsesThePackSize) {
    EXPECT_EQ(ladder::count_args(), 0U);
    EXPECT_EQ(ladder::count_args(1, 2, 3), 3U);
}

TEST(Variadic, JoinInsertsSeparatorsBetweenElements) {
    EXPECT_EQ(ladder::join("-", 1, 2, 3), "1-2-3");
    EXPECT_EQ(ladder::join(", ", std::string{"a"}), "a");
    EXPECT_EQ(ladder::join(", "), "");  // no elements, no separators
}

TEST(Variadic, SumThreeRoutesThroughTheTemplate) {
    EXPECT_EQ(ladder::sum_three(1, 2, 3), 6);
}

}  // namespace
