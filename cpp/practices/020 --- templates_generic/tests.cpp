/// @file
#include <type_traits>

#include <gtest/gtest.h>

#include "templates_generic.hpp"

namespace {

TEST(Templates, ClampWorksForAnyOrderedType) {
    EXPECT_EQ(ladder::clamp_value(5, 0, 10), 5);
    EXPECT_EQ(ladder::clamp_value(-3, 0, 10), 0);
    EXPECT_DOUBLE_EQ(ladder::clamp_value(2.5, 0.0, 2.0), 2.0);
}

TEST(Templates, PairDeducesTheCommonType) {
    const auto mixed = ladder::Pair(1, 2.5);
    static_assert(std::is_same_v<std::remove_cv_t<decltype(mixed)>, ladder::Pair<double>>,
                  "mixed-int/double Pair should deduce Pair<double>");
    EXPECT_DOUBLE_EQ(mixed.sum(), 3.5);

    const ladder::Pair<int> ints(2, 3);
    EXPECT_EQ(ints.sum(), 5);
}

TEST(Templates, KindSelectsTheMatchingSpecialisation) {
    EXPECT_EQ(ladder::Kind<int>::name, "value");
    EXPECT_EQ(ladder::Kind<int*>::name, "pointer");
    EXPECT_EQ(ladder::Kind<int&>::name, "reference");
}

TEST(Templates, NonTemplateConsumerUsesTheTemplate) {
    EXPECT_EQ(ladder::clamp_to_percent(150), 100);
    EXPECT_EQ(ladder::clamp_to_percent(-5), 0);
    EXPECT_EQ(ladder::clamp_to_percent(42), 42);
}

}  // namespace
