/// @file
#include <string_view>
#include <vector>

#include <gtest/gtest.h>

#include "const_constexpr_static_assert.hpp"

namespace {

// These run at compile time: a failure here stops the build, not just this test binary.
static_assert(ladder::factorial(0) == 1);
static_assert(ladder::fibonacci(7) == 13);
static_assert(ladder::category<int>() == std::string_view{"integral"});

TEST(CompileTime, MathMatchesTheCompileTimeAssertions) {
    EXPECT_EQ(ladder::factorial(5), 120);
    EXPECT_EQ(ladder::fibonacci(10), 55);
}

TEST(CompileTime, PrimeClassification) {
    EXPECT_TRUE(ladder::is_prime(2));
    EXPECT_TRUE(ladder::is_prime(97));
    EXPECT_FALSE(ladder::is_prime(1));
    EXPECT_FALSE(ladder::is_prime(100));
}

TEST(CompileTime, PrimesUpToUsesTheConstexprPredicate) {
    EXPECT_EQ(ladder::primes_up_to(20), (std::vector<int>{2, 3, 5, 7, 11, 13, 17, 19}));
}

TEST(CompileTime, CategorySelectsByType) {
    EXPECT_EQ(ladder::category<int>(), "integral");
    EXPECT_EQ(ladder::category<double>(), "floating");
    EXPECT_EQ(ladder::category<std::vector<int>>(), "other");
}

}  // namespace
