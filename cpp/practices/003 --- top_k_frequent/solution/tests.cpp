/// @file
#include <string>
#include <utility>
#include <vector>

#include <gtest/gtest.h>

#include "top_k_frequent.hpp"

namespace {

TEST(TopK, CountsAndOrdersByFrequency) {
    ladder::TopK topk(2);
    for (const char* token : {"a", "b", "a", "c", "a", "b"}) {
        topk.observe(token);
    }
    const auto result = topk.top();
    ASSERT_EQ(result.size(), 2u);
    EXPECT_EQ(result[0], (std::pair<std::string, int>{"a", 3}));
    EXPECT_EQ(result[1], (std::pair<std::string, int>{"b", 2}));
}

TEST(TopK, BreaksTiesByTokenAscending) {
    ladder::TopK topk(3);
    for (const char* token : {"pear", "apple", "fig"}) {  // all count 1
        topk.observe(token);
    }
    const auto result = topk.top();
    ASSERT_EQ(result.size(), 3u);
    EXPECT_EQ(result[0].first, "apple");
    EXPECT_EQ(result[1].first, "fig");
    EXPECT_EQ(result[2].first, "pear");
}

TEST(TopK, KLargerThanVocabReturnsEverything) {
    ladder::TopK topk(10);
    topk.observe("only");
    const auto result = topk.top();
    ASSERT_EQ(result.size(), 1u);
    EXPECT_EQ(result[0], (std::pair<std::string, int>{"only", 1}));
}

TEST(TopK, ZeroKReturnsEmpty) {
    ladder::TopK topk(0);
    topk.observe("x");
    EXPECT_TRUE(topk.top().empty());
    EXPECT_EQ(topk.distinct(), 1u);
}

}  // namespace
