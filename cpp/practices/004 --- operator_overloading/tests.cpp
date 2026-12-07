/// @file
#include <sstream>

#include <gtest/gtest.h>

#include "operator_overloading.hpp"

namespace {

using ladder::Vec2;

TEST(Vec2, AdditionAndSubtraction) {
    const Vec2 a{1.0, 2.0};
    const Vec2 b{3.0, 4.0};
    EXPECT_EQ(a + b, (Vec2{4.0, 6.0}));
    EXPECT_EQ(b - a, (Vec2{2.0, 2.0}));
    Vec2 c = a;
    c += b;
    EXPECT_EQ(c, (Vec2{4.0, 6.0}));
}

TEST(Vec2, ScalarMultiplicationIsCommutative) {
    const Vec2 v{1.0, -2.0};
    EXPECT_EQ(v * 3.0, (Vec2{3.0, -6.0}));
    EXPECT_EQ(3.0 * v, (Vec2{3.0, -6.0}));  // symmetric free function
    EXPECT_EQ(-v, (Vec2{-1.0, 2.0}));
}

TEST(Vec2, EqualityMatchesComponentwise) {
    EXPECT_EQ((Vec2{1.0, 2.0}), (Vec2{1.0, 2.0}));
    EXPECT_NE((Vec2{1.0, 2.0}), (Vec2{1.0, 3.0}));
}

TEST(Vec2, DotAndStream) {
    EXPECT_DOUBLE_EQ(ladder::dot(Vec2{1.0, 2.0}, Vec2{3.0, 4.0}), 11.0);
    std::ostringstream out;
    out << Vec2{1.5, -2.0};
    EXPECT_EQ(out.str(), "(1.5, -2)");
}

}  // namespace
