/// @file
#include <string>

#include <gtest/gtest.h>

#include "concepts_basic.hpp"

namespace {

// Compile-time proof that the constraints classify types correctly.
static_assert(ladder::Numeric<int>);
static_assert(ladder::Numeric<double>);
static_assert(!ladder::Numeric<std::string>);
static_assert(ladder::Addable<int>);
static_assert(ladder::Addable<std::string>);  // string + string is convertible to string
static_assert(requires { ladder::square(1); });  // square is usable for int
static_assert(
    requires { ladder::add_together(std::string("a"), std::string("b")); });  // and for string

TEST(Concepts, SquareWorksForArithmetic) {
    EXPECT_EQ(ladder::square(4), 16);
    EXPECT_DOUBLE_EQ(ladder::square(2.5), 6.25);
    EXPECT_EQ(ladder::square_int(5), 25);
}

TEST(Concepts, AddTogetherAcceptsNumbersAndStrings) {
    EXPECT_EQ(ladder::add_together(2, 3), 5);
    EXPECT_EQ(ladder::add_together(std::string("a"), std::string("b")), "ab");
}

TEST(Concepts, IsEvenIsIntegralOnly) {
    EXPECT_TRUE(ladder::is_even(4));
    EXPECT_FALSE(ladder::is_even(7));
}

TEST(Concepts, NumericKindReflectsTheConcept) {
    EXPECT_EQ(std::string(ladder::numeric_kind<int>()), "numeric");
    EXPECT_EQ(std::string(ladder::numeric_kind<double>()), "numeric");
    EXPECT_EQ(std::string(ladder::numeric_kind<std::string>()), "not-numeric");
}

}  // namespace
