/// @file
/// A tour of GoogleTest.  Read it top to bottom: each block adds one technique.
#include <stdexcept>
#include <tuple>
#include <vector>

#include <gtest/gtest.h>

#include "gtest_techniques.hpp"

namespace {

// 1. Plain TEST: the happy path, no shared state.
TEST(Stats, SumsAndMeans) {
    const std::vector<int> values{2, 4, 6};
    EXPECT_EQ(ladder::sum(values), 12);
    EXPECT_DOUBLE_EQ(ladder::mean(values), 4.0);
    EXPECT_EQ(ladder::sum({}), 0);
}

// 2. Exception assertions: the failure mode is part of the contract.
TEST(Stats, MeanOfEmptyThrows) {
    EXPECT_THROW((void)ladder::mean({}), std::invalid_argument);
}

// 3. Fixture (TEST_F): SetUp runs before every test; members are readable fixtures.
class StatsFixture : public ::testing::Test {
protected:
    void SetUp() override { values_ = {10, 20, 30, 40}; }

    std::vector<int> values_;
};

TEST_F(StatsFixture, UsesThePreparedVector) {
    EXPECT_EQ(ladder::sum(values_), 100);
    EXPECT_DOUBLE_EQ(ladder::mean(values_), 25.0);
}

TEST_F(StatsFixture, FixturesAreIndependent) {
    values_.push_back(50);  // mutate freely: the next test gets a fresh SetUp
    EXPECT_EQ(ladder::sum(values_), 150);
}

// 4. Parameterised test (TEST_P): one body, a table of cases, and SCOPED_TRACE to name the row.
class IsEven : public ::testing::TestWithParam<std::tuple<int, bool>> {};

TEST_P(IsEven, MatchesParity) {
    const auto [value, expected] = GetParam();
    SCOPED_TRACE(::testing::Message() << "value=" << value);
    EXPECT_EQ(ladder::is_even(value), expected);
}

INSTANTIATE_TEST_SUITE_P(Parity, IsEven,
                         ::testing::Values(std::make_tuple(0, true), std::make_tuple(1, false),
                                           std::make_tuple(-2, true), std::make_tuple(7, false)));

}  // namespace
