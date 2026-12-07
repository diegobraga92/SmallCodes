/// @file
#include "visitor_pattern.hpp"

#include <sstream>
#include <utility>

namespace ladder {

Number::Number(double value) : value_(value) {}
void Number::accept(ExprVisitor& visitor) const { visitor.visit(*this); }

Add::Add(std::unique_ptr<Expr> lhs, std::unique_ptr<Expr> rhs)
    : lhs_(std::move(lhs)), rhs_(std::move(rhs)) {}
void Add::accept(ExprVisitor& visitor) const { visitor.visit(*this); }

Mul::Mul(std::unique_ptr<Expr> lhs, std::unique_ptr<Expr> rhs)
    : lhs_(std::move(lhs)), rhs_(std::move(rhs)) {}
void Mul::accept(ExprVisitor& visitor) const { visitor.visit(*this); }

void Evaluator::visit(const Number& node) { result_ = node.value(); }

void Evaluator::visit(const Add& node) {
    node.lhs().accept(*this);
    const double left = result_;
    node.rhs().accept(*this);
    result_ = left + result_;
}

void Evaluator::visit(const Mul& node) {
    node.lhs().accept(*this);
    const double left = result_;
    node.rhs().accept(*this);
    result_ = left * result_;
}

void Printer::visit(const Number& node) {
    std::ostringstream out;
    out << node.value();
    text_ = out.str();
}

void Printer::visit(const Add& node) {
    node.lhs().accept(*this);
    const std::string left = text_;
    node.rhs().accept(*this);
    text_ = "(" + left + " + " + text_ + ")";
}

void Printer::visit(const Mul& node) {
    node.lhs().accept(*this);
    const std::string left = text_;
    node.rhs().accept(*this);
    text_ = "(" + left + " * " + text_ + ")";
}

std::unique_ptr<Expr> number(double value) { return std::make_unique<Number>(value); }

std::unique_ptr<Expr> add(std::unique_ptr<Expr> lhs, std::unique_ptr<Expr> rhs) {
    return std::make_unique<Add>(std::move(lhs), std::move(rhs));
}

std::unique_ptr<Expr> mul(std::unique_ptr<Expr> lhs, std::unique_ptr<Expr> rhs) {
    return std::make_unique<Mul>(std::move(lhs), std::move(rhs));
}

}  // namespace ladder
