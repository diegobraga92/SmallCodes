/// @file
#include <any>
#include <optional>
#include <string>

#include <gtest/gtest.h>

#include "variant_optional_any.hpp"

namespace {

TEST(Variant, VisitRendersEveryAlternative) {
    EXPECT_EQ(ladder::to_string(ladder::Value{std::monostate{}}), "empty");
    EXPECT_EQ(ladder::to_string(ladder::Value{42}), "42");
    EXPECT_EQ(ladder::to_string(ladder::Value{2.5}), "2.5");
    EXPECT_EQ(ladder::to_string(ladder::Value{std::string("hi")}), "hi");
}

TEST(Variant, AsNumberConvertsOnlyArithmeticAlternatives) {
    EXPECT_DOUBLE_EQ(ladder::as_number(ladder::Value{7}), 7.0);
    EXPECT_DOUBLE_EQ(ladder::as_number(ladder::Value{1.5}), 1.5);
    EXPECT_DOUBLE_EQ(ladder::as_number(ladder::Value{std::string("7")}), 0.0);
    EXPECT_DOUBLE_EQ(ladder::as_number(ladder::Value{std::monostate{}}), 0.0);
}

TEST(Optional, ParsePositiveRejectsEverythingButAPositiveInteger) {
    EXPECT_EQ(ladder::parse_positive("42"), 42);
    EXPECT_EQ(ladder::parse_positive("0"), std::nullopt);
    EXPECT_EQ(ladder::parse_positive("-3"), std::nullopt);
    EXPECT_EQ(ladder::parse_positive("4x"), std::nullopt);
    EXPECT_EQ(ladder::parse_positive(""), std::nullopt);
}

TEST(Any, DescribeReportsTheDynamicType) {
    EXPECT_EQ(ladder::describe_any(std::any{}), "nothing");
    EXPECT_EQ(ladder::describe_any(std::any{5}), "int:5");
    EXPECT_EQ(ladder::describe_any(std::any{std::string("yo")}), "string:yo");
}

}  // namespace
