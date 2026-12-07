/// @file
/// The classic Visitor (double dispatch): operations live outside the node types and reach them
/// through `accept`.  Adding a new operation (evaluation, printing) never touches the node classes.
#pragma once

#include <memory>
#include <string>

namespace ladder {

class Number;
class Add;
class Mul;

/// One method per concrete node; each visitor supplies the behaviour.
class ExprVisitor {
public:
    virtual ~ExprVisitor() = default;
    virtual void visit(const Number& node) = 0;
    virtual void visit(const Add& node) = 0;
    virtual void visit(const Mul& node) = 0;
};

/// The element base: it only knows how to hand itself to a visitor.
class Expr {
public:
    virtual ~Expr() = default;
    virtual void accept(ExprVisitor& visitor) const = 0;
};

class Number : public Expr {
public:
    explicit Number(double value);
    void accept(ExprVisitor& visitor) const override;
    [[nodiscard]] double value() const { return value_; }

private:
    double value_;
};

class Add : public Expr {
public:
    Add(std::unique_ptr<Expr> lhs, std::unique_ptr<Expr> rhs);
    void accept(ExprVisitor& visitor) const override;
    [[nodiscard]] const Expr& lhs() const { return *lhs_; }
    [[nodiscard]] const Expr& rhs() const { return *rhs_; }

private:
    std::unique_ptr<Expr> lhs_;
    std::unique_ptr<Expr> rhs_;
};

class Mul : public Expr {
public:
    Mul(std::unique_ptr<Expr> lhs, std::unique_ptr<Expr> rhs);
    void accept(ExprVisitor& visitor) const override;
    [[nodiscard]] const Expr& lhs() const { return *lhs_; }
    [[nodiscard]] const Expr& rhs() const { return *rhs_; }

private:
    std::unique_ptr<Expr> lhs_;
    std::unique_ptr<Expr> rhs_;
};

/// Operation 1: compute the numeric value.
class Evaluator : public ExprVisitor {
public:
    void visit(const Number& node) override;
    void visit(const Add& node) override;
    void visit(const Mul& node) override;
    [[nodiscard]] double result() const { return result_; }

private:
    double result_ = 0.0;
};

/// Operation 2: render fully parenthesised infix text.
class Printer : public ExprVisitor {
public:
    void visit(const Number& node) override;
    void visit(const Add& node) override;
    void visit(const Mul& node) override;
    [[nodiscard]] const std::string& text() const { return text_; }

private:
    std::string text_;
};

// Small builders so tests can assemble expressions without unique_ptr noise everywhere.
[[nodiscard]] std::unique_ptr<Expr> number(double value);
[[nodiscard]] std::unique_ptr<Expr> add(std::unique_ptr<Expr> lhs, std::unique_ptr<Expr> rhs);
[[nodiscard]] std::unique_ptr<Expr> mul(std::unique_ptr<Expr> lhs, std::unique_ptr<Expr> rhs);

}  // namespace ladder
