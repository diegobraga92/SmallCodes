/// @file
#include <cstdio>

#include "visitor_pattern.hpp"

int main() {
    // 2 + 3 * 4
    auto expr = ladder::add(ladder::number(2), ladder::mul(ladder::number(3), ladder::number(4)));

    ladder::Evaluator evaluator;
    expr->accept(evaluator);

    ladder::Printer printer;
    expr->accept(printer);

    std::printf("%s = %g\n", printer.text().c_str(), evaluator.result());
    return 0;
}
