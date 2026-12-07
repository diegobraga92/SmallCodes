/// @file
#include <string_view>

#include <gtest/gtest.h>

#include "string_view_text.hpp"

namespace {

TEST(StringView, TrimRemovesSurroundingWhitespace) {
    EXPECT_EQ(ladder::trim("  hi  "), "hi");
    EXPECT_EQ(ladder::trim("\t\n x \r\n"), "x");
    EXPECT_EQ(ladder::trim("   "), "");
    EXPECT_EQ(ladder::trim("no-space"), "no-space");
}

TEST(StringView, SplitKeepsEmptyFields) {
    const auto parts = ladder::split("a,,c", ',');
    ASSERT_EQ(parts.size(), 3U);
    EXPECT_EQ(parts[0], "a");
    EXPECT_EQ(parts[1], "");
    EXPECT_EQ(parts[2], "c");
}

TEST(StringView, SplitWithoutDelimiterYieldsTheWholeView) {
    const auto parts = ladder::split("solo", ',');
    ASSERT_EQ(parts.size(), 1U);
    EXPECT_EQ(parts[0], "solo");
}

TEST(StringView, StartsWithChecksThePrefix) {
    EXPECT_TRUE(ladder::starts_with("foobar", "foo"));
    EXPECT_FALSE(ladder::starts_with("foobar", "bar"));
}

TEST(StringView, ToUpperOwnsItsResult) {
    EXPECT_EQ(ladder::to_upper("MiXeD"), "MIXED");
}

}  // namespace
