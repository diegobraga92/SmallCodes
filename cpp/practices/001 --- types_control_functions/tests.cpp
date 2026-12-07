/// @file
#include <gtest/gtest.h>

#include "types_control_functions.hpp"

namespace {

using ladder::ParseError;

TEST(ParseInt, AcceptsWellFormedIntegers) {
    EXPECT_EQ(ladder::parse_int("0").value(), 0);
    EXPECT_EQ(ladder::parse_int("42").value(), 42);
    EXPECT_EQ(ladder::parse_int("-17").value(), -17);
    EXPECT_EQ(ladder::parse_int("+8").value(), 8);
}

TEST(ParseInt, RejectsEmptyAndGarbage) {
    EXPECT_EQ(ladder::parse_int("").error(), ParseError::Empty);
    EXPECT_EQ(ladder::parse_int("12x").error(), ParseError::NotANumber);
    EXPECT_EQ(ladder::parse_int("x").error(), ParseError::NotANumber);
    EXPECT_EQ(ladder::parse_int(" 1").error(), ParseError::NotANumber);  // no leading blanks
}

TEST(ParseInt, DetectsOverflow) {
    EXPECT_EQ(ladder::parse_int("99999999999999999999").error(), ParseError::OutOfRange);
}

TEST(Clamp, ConstrainsToRange) {
    EXPECT_EQ(ladder::clamp(5, 0, 10), 5);
    EXPECT_EQ(ladder::clamp(-3, 0, 10), 0);
    EXPECT_EQ(ladder::clamp(99, 0, 10), 10);
    EXPECT_EQ(ladder::clamp(7, 10, 0), 10);  // empty range clamps to low
}

TEST(Sign, ClassifiesEveryCase) {
    EXPECT_EQ(ladder::sign_of(-4), "negative");
    EXPECT_EQ(ladder::sign_of(0), "zero");
    EXPECT_EQ(ladder::sign_of(9), "positive");
    EXPECT_EQ(ladder::describe(ParseError::Empty), "empty input");
}

}  // namespace
