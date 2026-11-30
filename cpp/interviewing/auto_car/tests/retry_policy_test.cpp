#include "retry_policy.h"

#include <gtest/gtest.h>

using namespace vehicle;
using namespace std::chrono_literals;

TEST(RetryPolicyTest, UsesExponentialBackoff) {
    RetryPolicy policy(4, 100ms, 1000ms);

    EXPECT_EQ(policy.delay_for(0).value(), 100ms);
    EXPECT_EQ(policy.delay_for(1).value(), 200ms);
    EXPECT_EQ(policy.delay_for(2).value(), 400ms);
    EXPECT_EQ(policy.delay_for(3).value(), 800ms);
}

TEST(RetryPolicyTest, StopsAtMaximumDelay) {
    RetryPolicy policy(10, 100ms, 500ms);

    EXPECT_EQ(policy.delay_for(3).value(), 500ms);
    EXPECT_EQ(policy.delay_for(4).value(), 500ms);
}

TEST(RetryPolicyTest, StopsAfterRetryBudget) {
    RetryPolicy policy(2, 100ms, 500ms);

    EXPECT_TRUE(policy.delay_for(0).has_value());
    EXPECT_TRUE(policy.delay_for(1).has_value());
    EXPECT_FALSE(policy.delay_for(2).has_value());
}
