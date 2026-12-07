/// @file
#include <limits>

#include <gtest/gtest.h>

#include "safe_division_expected.hpp"

namespace {

using ladder::DivError;

TEST(SafeDivide, DividesCleanly) {
    EXPECT_EQ(ladder::divide(10, 2).value(), 5);
    EXPECT_EQ(ladder::divide(-9, 3).value(), -3);
    EXPECT_EQ(ladder::divide(7, 2).value(), 3);  // integer division truncates
}

TEST(SafeDivide, ZeroDenominatorIsReported) {
    EXPECT_EQ(ladder::divide(1, 0).error(), DivError::DivisionByZero);
    EXPECT_EQ(ladder::modulo(1, 0).error(), DivError::DivisionByZero);
}

TEST(SafeDivide, DetectsTheSignedOverflowCase) {
    constexpr int kMin = std::numeric_limits<int>::min();
    EXPECT_EQ(ladder::divide(kMin, -1).error(), DivError::Overflow);
    EXPECT_EQ(ladder::modulo(kMin, -1).error(), DivError::Overflow);
}

TEST(SafeDivide, ModuloKeepsTheSignOfTheDividend) {
    EXPECT_EQ(ladder::modulo(10, 3).value(), 1);
    EXPECT_EQ(ladder::modulo(-10, 3).value(), -1);
}

}  // namespace
