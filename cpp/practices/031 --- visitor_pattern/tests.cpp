/// @file
#include <gtest/gtest.h>

#include "visitor_pattern.hpp"

namespace {

TEST(Visitor, EvaluatorComputesArithmetic) {
    // 2 + 3 * 4 = 14 (multiplication happens deeper in the tree)
    auto expr = ladder::add(ladder::number(2), ladder::mul(ladder::number(3), ladder::number(4)));

    ladder::Evaluator evaluator;
    expr->accept(evaluator);
    EXPECT_DOUBLE_EQ(evaluator.result(), 14.0);
}

TEST(Visitor, PrinterIsASecondOperationOnTheSameNodes) {
    auto expr = ladder::add(ladder::number(1), ladder::number(2));

    ladder::Printer printer;
    expr->accept(printer);
    EXPECT_EQ(printer.text(), "(1 + 2)");
}

TEST(Visitor, NestedExpressionPrintsWithParentheses) {
    auto expr = ladder::mul(ladder::add(ladder::number(1), ladder::number(2)), ladder::number(3));

    ladder::Printer printer;
    expr->accept(printer);
    EXPECT_EQ(printer.text(), "((1 + 2) * 3)");

    ladder::Evaluator evaluator;
    expr->accept(evaluator);
    EXPECT_DOUBLE_EQ(evaluator.result(), 9.0);
}

}  // namespace
