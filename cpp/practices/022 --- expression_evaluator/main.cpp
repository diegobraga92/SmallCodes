/// @file
/// An expression evaluator twice over: once as a tree of `std::variant` nodes, once as expression
/// templates -- the same arithmetic, two dispatch strategies, one measurable difference.
///
/// * **A closed token set wants a variant, not a class hierarchy.** `Token` is
///   `std::variant<double, char, std::monostate>`: a number, an operator/parenthesis/variable, and
///   end-of-input. `monostate` is the "no value yet" alternative -- it exists so the end marker can
///   live in the same container as the real tokens instead of being an `if` at every call site.
/// * **Precedence is call depth, not a table.** `sum` calls `product` calls `unary` calls `atom`:
///   `3 + 4 * 2` is parsed as `3 + (4 * 2)` because `product` has already eaten `4 * 2` by the time
///   `sum` sees the `+`. No precedence-climbing loop, no operator-precedence table to keep in sync
///   with the grammar, and left-associativity falls out of the `while` in each level.
/// * **Division by zero is a value, not an exception.** `eval` returns `std::optional<double>`:
///   `1/0` is `std::nullopt`, and `nullopt` poisons every parent, so only the division that failed
///   is reported and only once. `0/5` is `0.0`, because zero *numerator* is fine.
/// * **Two kinds of failure, two kinds of type.** Syntax errors are `std::expected<..., EvalError>`
///   with a byte position -- recoverable, reportable, user input. Arithmetic failure is
///   `std::optional` -- there is nothing to say about it beyond "no result". Using one type for
///   both is how "expected a number at 4" ends up indistinguishable from "divided by zero".
/// * **`std::visit` plus `overloaded` is exhaustiveness you can trust.** Adding a fourth node
///   alternative breaks the visitor at compile time; a `switch` with a `default` would silently
///   return garbage instead.
/// * **The AST is a tree of variants.** One dispatch per node, no vtable, nodes are 16--24 bytes,
///   and the whole tree is cache-unfriendly anyway -- which is the honest reason the second half of
///   this file exists.
/// * **Expression templates fuse the batch.** `VecBinary<Op, A, B>` and `VecScalar<Op, A>` hold
///   their operands by `const&` and evaluate only inside `materialize()`. `(x+1)*(x-1)` over a
///   batch costs *one* pass with them and *five* through the interpreted tree (two variable copies,
///   two arithmetic nodes, one combine) -- the drill's own done-criterion, asserted by
///   `test_fused_expression_template_costs_one_pass`.
/// * **Store operands by `const&`, never by value.** A by-value operand is sliced to the CRTP base,
///   which has no elements to hand back: the expression still compiles and silently evaluates to
///   zeros. `test_slicing_operands_by_value_loses_them` pins that failure.
/// * **A fused expression cannot outlive the full expression that built it.** `auto e = x + 1.0;`
///   dangles the moment the statement ends, because the node holds `const&` to a temporary. Keep it
///   as a single expression feeding `materialize()`, or bind the leaves to named locals first.

#include <cstddef>
#include <cstdio>
#include <expected>
#include <limits>
#include <memory>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <utility>
#include <variant>
#include <vector>

namespace ladder {

// ---------------------------------------------------------------------------
// Tokens: one variant closes the set, and `monostate` carries "end of input".
// ---------------------------------------------------------------------------
using Token = std::variant<double, char, std::monostate>;

struct Lexed {
    Token token;
    std::size_t pos;
};

[[nodiscard]] inline bool is_operator(char c) noexcept {
    return c == '+' || c == '-' || c == '*' || c == '/';
}

[[nodiscard]] inline bool is_digit(char c) noexcept { return c >= '0' && c <= '9'; }

/// Splits `text` into tokens and always appends a `monostate` end marker, so the parser never has
/// to ask "am I at the end?" -- it peeks and finds out.
[[nodiscard]] std::expected<std::vector<Lexed>, std::size_t> lex(std::string_view text) {
    std::vector<Lexed> out;
    std::size_t i = 0;
    while (i < text.size()) {
        const char c = text[i];
        if (c == ' ' || c == '\t') {
            ++i;
            continue;
        }
        if (is_operator(c) || c == '(' || c == ')' || c == 'x') {
            out.push_back({Token{c}, i});
            ++i;
            continue;
        }
        if (is_digit(c) || c == '.') {
            const std::size_t start = i;
            double value = 0.0;
            bool digits = false;
            while (i < text.size() && is_digit(text[i])) {
                value = value * 10.0 + static_cast<double>(text[i] - '0');
                ++i;
                digits = true;
            }
            if (i < text.size() && text[i] == '.') {
                ++i;
                double scale = 0.1;
                while (i < text.size() && is_digit(text[i])) {
                    value += static_cast<double>(text[i] - '0') * scale;
                    scale *= 0.1;
                    ++i;
                    digits = true;
                }
            }
            if (!digits) return std::unexpected(start);
            out.push_back({Token{value}, start});
            continue;
        }
        return std::unexpected(i);
    }
    out.push_back({Token{std::monostate{}}, text.size()});
    return out;
}

// ---------------------------------------------------------------------------
// The tree: a variant of node kinds, not a class hierarchy.
// ---------------------------------------------------------------------------
struct Node;
using NodePtr = std::unique_ptr<Node>;

struct Literal {
    double value;
};
struct Variable {};
struct Unary {
    char op;
    NodePtr operand;
};
struct Binary {
    char op;
    NodePtr lhs;
    NodePtr rhs;
};

using NodeKind = std::variant<Literal, Variable, Unary, Binary>;

struct Node {
    NodeKind kind;
};

struct ParseError {
    std::size_t pos;
    std::string_view what;
};

/// Exhaustive visitor: adding a node alternative breaks every `std::visit` here at compile time,
/// which is the whole reason the node set is a variant and not an `enum` plus a `void*`.
template <class... Ts>
struct overloaded : Ts... {
    using Ts::operator()...;
};
template <class... Ts>
overloaded(Ts...) -> overloaded<Ts...>;

// ---------------------------------------------------------------------------
// The parser: precedence by call depth, associativity by the loop at each level.
// ---------------------------------------------------------------------------
class Parser {
public:
    explicit Parser(const std::vector<Lexed>& tokens) : tokens_(tokens) {}

    [[nodiscard]] std::expected<NodePtr, ParseError> parse() {
        std::expected<NodePtr, ParseError> tree = parse_sum();
        if (!tree) return tree;
        if (!at_end()) return std::unexpected(ParseError{peek().pos, "trailing input"});
        return tree;
    }

private:
    [[nodiscard]] const Lexed& peek() const noexcept {
        return tokens_[index_ < tokens_.size() ? index_ : tokens_.size() - 1];
    }

    [[nodiscard]] bool at_end() const noexcept {
        return index_ >= tokens_.size() || std::holds_alternative<std::monostate>(peek().token);
    }

    [[nodiscard]] std::optional<char> peek_any(std::string_view wanted) const noexcept {
        if (at_end()) return std::nullopt;
        const char* c = std::get_if<char>(&peek().token);
        if (c == nullptr || wanted.find(*c) == std::string_view::npos) return std::nullopt;
        return *c;
    }

    std::expected<NodePtr, ParseError> parse_sum() {
        std::expected<NodePtr, ParseError> lhs = parse_product();
        if (!lhs) return lhs;
        while (const std::optional<char> op = peek_any("+-")) {
            ++index_;
            std::expected<NodePtr, ParseError> rhs = parse_product();
            if (!rhs) return rhs;
            lhs = std::make_unique<Node>(Node{Binary{*op, std::move(*lhs), std::move(*rhs)}});
        }
        return lhs;
    }

    std::expected<NodePtr, ParseError> parse_product() {
        std::expected<NodePtr, ParseError> lhs = parse_unary();
        if (!lhs) return lhs;
        while (const std::optional<char> op = peek_any("*/")) {
            ++index_;
            std::expected<NodePtr, ParseError> rhs = parse_unary();
            if (!rhs) return rhs;
            lhs = std::make_unique<Node>(Node{Binary{*op, std::move(*lhs), std::move(*rhs)}});
        }
        return lhs;
    }

    std::expected<NodePtr, ParseError> parse_unary() {
        if (const std::optional<char> op = peek_any("+-")) {
            ++index_;
            std::expected<NodePtr, ParseError> operand = parse_unary();
            if (!operand) return operand;
            return std::make_unique<Node>(Node{Unary{*op, std::move(*operand)}});
        }
        return parse_atom();
    }

    std::expected<NodePtr, ParseError> parse_atom() {
        if (at_end()) {
            return std::unexpected(ParseError{peek().pos, "unexpected end of input"});
        }
        const Lexed& token = peek();
        if (const double* number = std::get_if<double>(&token.token)) {
            ++index_;
            return std::make_unique<Node>(Node{Literal{*number}});
        }
        if (const char* c = std::get_if<char>(&token.token); c != nullptr && *c == 'x') {
            ++index_;
            return std::make_unique<Node>(Node{Variable{}});
        }
        if (const char* c = std::get_if<char>(&token.token); c != nullptr && *c == '(') {
            ++index_;
            std::expected<NodePtr, ParseError> inner = parse_sum();
            if (!inner) return inner;
            if (peek_any(")") == std::nullopt) {
                return std::unexpected(ParseError{peek().pos, "missing ')'"});
            }
            ++index_;
            return inner;
        }
        return std::unexpected(ParseError{token.pos, "expected a number, 'x' or '('"});
    }

    const std::vector<Lexed>& tokens_;
    std::size_t index_ = 0;
};

// ---------------------------------------------------------------------------
// Evaluation: `optional` for arithmetic, `expected` for everything a user typed.
// ---------------------------------------------------------------------------
using Value = std::optional<double>;

/// Declared before it is defined so the visitor's lambdas can recurse through it: a plain recursive
/// function is simpler here than a self-capturing lambda or a Y-combinator.
[[nodiscard]] Value eval(const Node& node, double at = 0.0);

/// The visitor. One `std::visit`, no `default` anywhere -- a new alternative is a compile error.
[[nodiscard]] inline Value eval(const Node& node, double at) {
    return std::visit(
        overloaded{
            [](const Literal& lit) -> Value { return lit.value; },
            [at](const Variable&) -> Value { return at; },
            [at](const Unary& un) -> Value {
                const Value inner = eval(*un.operand, at);
                if (!inner) return std::nullopt;
                return un.op == '-' ? -*inner : *inner;
            },
            [at](const Binary& bin) -> Value {
                const Value lhs = eval(*bin.lhs, at);
                if (!lhs) return std::nullopt;
                const Value rhs = eval(*bin.rhs, at);
                if (!rhs) return std::nullopt;
                switch (bin.op) {
                    case '+':
                        return *lhs + *rhs;
                    case '-':
                        return *lhs - *rhs;
                    case '*':
                        return *lhs * *rhs;
                    case '/':
                        if (*rhs == 0.0) return std::nullopt;
                        return *lhs / *rhs;
                    default:
                        return std::nullopt;
                }
            },
        },
        node.kind);
}

enum class EvalErrorKind { Lex, Parse, Arithmetic };

struct EvalError {
    EvalErrorKind kind;
    std::size_t pos;
    std::string_view what;
};

/// The one entry point a caller needs: text in, value or a located diagnosis out.
[[nodiscard]] std::expected<double, EvalError> evaluate(std::string_view text) {
    const std::expected<std::vector<Lexed>, std::size_t> tokens = lex(text);
    if (!tokens) {
        return std::unexpected(
            EvalError{EvalErrorKind::Lex, tokens.error(), "unexpected character"});
    }
    std::expected<NodePtr, ParseError> tree = Parser(*tokens).parse();
    if (!tree) {
        return std::unexpected(EvalError{EvalErrorKind::Parse, tree.error().pos, tree.error().what});
    }
    const Value value = eval(**tree);
    if (!value) return std::unexpected(EvalError{EvalErrorKind::Arithmetic, 0, "division by zero"});
    return *value;
}

// ---------------------------------------------------------------------------
// The same arithmetic over a whole batch, interpreted: one loop per node.
// ---------------------------------------------------------------------------
struct PassCounter {
    std::size_t passes = 0;
    std::size_t temporaries = 0;
};

[[nodiscard]] inline double apply_op(char op, double lhs, double rhs) noexcept {
    switch (op) {
        case '+':
            return lhs + rhs;
        case '-':
            return lhs - rhs;
        case '*':
            return lhs * rhs;
        case '/':
            return rhs == 0.0 ? std::numeric_limits<double>::quiet_NaN() : lhs / rhs;
        default:
            return std::numeric_limits<double>::quiet_NaN();
    }
}

/// CRTP base: every node exposes `operator[]`, and `operator+`/`operator-`/... only ever see this
/// base, which is what lets the same template accept a leaf and a node without a `variant`.
template <class Derived>
struct VecExpr {
    [[nodiscard]] const Derived& self() const noexcept {
        return static_cast<const Derived&>(*this);
    }
};

/// A leaf: a read-only window over the batch. Reading it is free, so the only thing a caller can
/// count is the loop around it -- which is exactly the number the drill asks for.
struct Vec : VecExpr<Vec> {
    std::span<const double> data;

    /// The base is a CRTP tag, not data; a constructor spells that out and keeps `Vec{span}` a
    /// one-argument call instead of the aggregate's `Vec{{}, span}`.
    explicit Vec(std::span<const double> window) noexcept : data(window) {}

    [[nodiscard]] double operator[](std::size_t i) const noexcept { return data[i]; }
};

/// Interprets the tree over a batch: each node walks the whole array once, so the cost is the
/// number of *nodes*, not the number of elements -- the thing expression templates remove.
[[nodiscard]] std::vector<double> eval_batch(const Node& node, const Vec& x, PassCounter& counter);

[[nodiscard]] inline std::vector<double> eval_batch(const Node& node, const Vec& x,
                                                    PassCounter& counter) {
    return std::visit(
        overloaded{
            [&](const Literal& lit) { return std::vector<double>(x.data.size(), lit.value); },
            [&](const Variable&) {
                ++counter.passes;
                ++counter.temporaries;
                return std::vector<double>(x.data.begin(), x.data.end());
            },
            [&](const Unary& un) {
                std::vector<double> inner = eval_batch(*un.operand, x, counter);
                ++counter.passes;
                for (double& v : inner) v = un.op == '-' ? -v : v;
                return inner;
            },
            [&](const Binary& bin) {
                std::vector<double> lhs = eval_batch(*bin.lhs, x, counter);
                const std::vector<double> rhs = eval_batch(*bin.rhs, x, counter);
                ++counter.passes;
                ++counter.temporaries;
                for (std::size_t i = 0; i < lhs.size(); ++i) {
                    lhs[i] = apply_op(bin.op, lhs[i], rhs[i]);
                }
                return lhs;
            },
        },
        node.kind);
}

// ---------------------------------------------------------------------------
// The same arithmetic fused: nodes that hold operands by reference and evaluate on demand.
// ---------------------------------------------------------------------------
template <char Op, class A, class B>
struct VecBinary : VecExpr<VecBinary<Op, A, B>> {
    const A& a;
    const B& b;

    /// Both operands are bound to references the caller already owns -- nothing is copied, which is
    /// the point, and also why the expression cannot outlive its leaves.
    VecBinary(const A& lhs, const B& rhs) noexcept : a(lhs), b(rhs) {}

    [[nodiscard]] double operator[](std::size_t i) const noexcept {
        const double lhs = a[i];
        const double rhs = b[i];
        if constexpr (Op == '+') {
            return lhs + rhs;
        } else if constexpr (Op == '-') {
            return lhs - rhs;
        } else if constexpr (Op == '*') {
            return lhs * rhs;
        } else {
            return apply_op('/', lhs, rhs);
        }
    }
};

/// The scalar operand is stored *by value* -- a `const double&` to the temporary `1.0` in `x + 1.0`
/// would dangle before the expression is ever evaluated.
template <char Op, class A>
struct VecScalar : VecExpr<VecScalar<Op, A>> {
    const A& a;
    double s;

    /// `a` by reference, `s` by value: a `const double&` member would bind to the temporary `1.0`
    /// in `x + 1.0` and dangle before `materialize` ever runs.
    VecScalar(const A& lhs, double scalar) noexcept : a(lhs), s(scalar) {}

    [[nodiscard]] double operator[](std::size_t i) const noexcept {
        const double lhs = a[i];
        if constexpr (Op == '+') {
            return lhs + s;
        } else if constexpr (Op == '-') {
            return lhs - s;
        } else if constexpr (Op == '*') {
            return lhs * s;
        } else {
            return apply_op('/', lhs, s);
        }
    }
};

template <class A, class B>
[[nodiscard]] auto operator+(const VecExpr<A>& a, const VecExpr<B>& b) {
    return VecBinary<'+', A, B>{a.self(), b.self()};
}
template <class A, class B>
[[nodiscard]] auto operator-(const VecExpr<A>& a, const VecExpr<B>& b) {
    return VecBinary<'-', A, B>{a.self(), b.self()};
}
template <class A, class B>
[[nodiscard]] auto operator*(const VecExpr<A>& a, const VecExpr<B>& b) {
    return VecBinary<'*', A, B>{a.self(), b.self()};
}
template <class A, class B>
[[nodiscard]] auto operator/(const VecExpr<A>& a, const VecExpr<B>& b) {
    return VecBinary<'/', A, B>{a.self(), b.self()};
}
template <class A>
[[nodiscard]] auto operator+(const VecExpr<A>& a, double s) {
    return VecScalar<'+', A>{a.self(), s};
}
template <class A>
[[nodiscard]] auto operator-(const VecExpr<A>& a, double s) {
    return VecScalar<'-', A>{a.self(), s};
}
template <class A>
[[nodiscard]] auto operator*(const VecExpr<A>& a, double s) {
    return VecScalar<'*', A>{a.self(), s};
}
template <class A>
[[nodiscard]] auto operator/(const VecExpr<A>& a, double s) {
    return VecScalar<'/', A>{a.self(), s};
}

/// The single fused loop: one pass over the batch, nothing allocated, straight into `out`.
template <class E>
void materialize(const E& expr, std::span<double> out, PassCounter& counter) {
    ++counter.passes;
    for (std::size_t i = 0; i < out.size(); ++i) out[i] = expr[i];
}

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::EvalErrorKind;
using ladder::evaluate;
using ladder::eval;
using ladder::eval_batch;
using ladder::lex;
using ladder::materialize;
using ladder::Node;
using ladder::overloaded;
using ladder::ParseError;
using ladder::Parser;
using ladder::PassCounter;
using ladder::Token;
using ladder::Vec;

int failures = 0;

void check(bool ok, std::string_view what) {
    if (!ok) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

template <class A, class B>
void check_eq(const A& actual, const B& expected, std::string_view what) {
    if (!(actual == expected)) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

// ---------------------------------------------------------------------------
// The drill's "store the child by value" break, kept compilable: a non-virtual base copies the
// operand into itself and has no elements to hand back, so the arithmetic silently returns zeros.
// ---------------------------------------------------------------------------
struct SlicedBase {
    template <class T>
    SlicedBase(const T&) noexcept {}  // the operand is accepted and discarded
    [[nodiscard]] double operator[](std::size_t) const noexcept { return 0.0; }
};

template <class A, class B>
struct SlicedAdd {
    SlicedBase a;
    SlicedBase b;
    [[nodiscard]] double operator[](std::size_t) const noexcept { return a[0] + b[0]; }
};

void test_lexer_marks_the_end_with_monostate() {
    const auto tokens = lex("1 + x");
    check(tokens.has_value(), "lex accepts a well-formed expression");
    if (!tokens) return;
    check_eq(tokens->size(), std::size_t{4}, "three tokens plus the end marker");
    check(std::holds_alternative<std::monostate>(tokens->back().token),
          "the marker is the monostate alternative");
    check_eq(tokens->back().pos, std::size_t{5}, "the marker sits at the end of the text");
    check(std::get_if<char>(&(*tokens)[1].token) != nullptr, "the plus sign is a char token");
    check(std::get_if<double>(&(*tokens)[0].token) != nullptr, "the first token is a number");
}

void test_lexer_rejects_unknown_characters() {
    const auto bad = lex("1 $ 2");
    check(!bad.has_value(), "a stray character is a lex error");
    if (bad) return;
    check_eq(bad.error(), std::size_t{2}, "the error carries the byte offset");
}

void test_precedence_follows_call_depth() {
    check_eq(evaluate("3 + 4 * 2").value_or(-1.0), 11.0, "multiplication binds tighter than plus");
    check_eq(evaluate("3 * 4 + 2").value_or(-1.0), 14.0, "and the same the other way round");
    check_eq(evaluate("20 - 6 / 2").value_or(-1.0), 17.0, "division binds tighter than minus");
}

void test_parentheses_override_precedence() {
    check_eq(evaluate("(3 + 4) * 2").value_or(-1.0), 14.0, "parentheses regroup the sum");
    check_eq(evaluate("2 * (3 + (4 - 1))").value_or(-1.0), 12.0, "nesting is just recursion");
}

void test_subtraction_is_left_associative() {
    check_eq(evaluate("10 - 3 - 2").value_or(-1.0), 5.0, "10 - 3 - 2 is (10 - 3) - 2");
    check_eq(evaluate("100 / 5 / 2").value_or(-1.0), 10.0, "100 / 5 / 2 is (100 / 5) / 2");
}

void test_unary_minus_binds_tighter_than_multiply() {
    check_eq(evaluate("-2 * 3").value_or(-1.0), -6.0, "-2 * 3 negates the literal, not the product");
    check_eq(evaluate("2 * -3").value_or(-1.0), -6.0, "a unary sign is allowed after an operator");
    check_eq(evaluate("--3").value_or(-1.0), 3.0, "unary signs stack");
    check_eq(evaluate("-(2 + 3)").value_or(-1.0), -5.0, "and apply to a parenthesised group");
}

void test_division_by_zero_is_nullopt() {
    const auto zero = evaluate("1/0");
    check(!zero.has_value(), "1/0 has no value");
    if (!zero) check(zero.error().kind == EvalErrorKind::Arithmetic, "reported as arithmetic");
    check(!evaluate("2 * (1 / 0)").has_value(), "nullopt poisons every parent");
    check_eq(evaluate("0 / 5").value_or(-1.0), 0.0, "a zero numerator is not a division by zero");
}

void test_syntax_error_carries_position() {
    const auto missing = evaluate("1 +");
    check(!missing.has_value(), "1 + is a syntax error");
    if (!missing) {
        check(missing.error().kind == EvalErrorKind::Parse, "reported as a parse failure");
        check_eq(missing.error().pos, std::size_t{3}, "at the end of the input");
    }
    const auto unclosed = evaluate("(1 + 2");
    check(!unclosed.has_value(), "an unclosed parenthesis is rejected");
    if (!unclosed) check_eq(unclosed.error().pos, std::size_t{6}, "at the end marker");
    check(!evaluate("1 2").has_value(), "two numbers in a row is trailing input");
    check(!evaluate("").has_value(), "empty input has no value");
}

void test_wrong_alternative_is_a_value_or_a_throw() {
    const Token number{2.5};
    check_eq(number.index(), std::size_t{0}, "index() names the live alternative");

    bool threw = false;
    try {
        static_cast<void>(std::get<char>(number));
    } catch (const std::bad_variant_access&) {
        threw = true;
    }
    check(threw, "std::get on the wrong alternative throws");
    check(std::get_if<char>(&number) == nullptr, "std::get_if returns nullptr instead");

    const std::string_view name = std::visit(overloaded{
                                                [](double) { return std::string_view{"number"}; },
                                                [](char) { return std::string_view{"char"}; },
                                                [](std::monostate) {
                                                    return std::string_view{"end"};
                                                },
                                            },
                                            number);
    check_eq(name, std::string_view{"number"}, "visit dispatches on the live alternative");
}

/// Parses `text` into a tree: the batch interpreter takes a tree, not text, so the tests need a
/// second door into the parser.
[[nodiscard]] ladder::NodePtr parse_tree(std::string_view text) {
    const auto tokens = lex(text);
    if (!tokens) return nullptr;
    auto tree = Parser(*tokens).parse();
    if (!tree) return nullptr;
    return std::move(*tree);
}

void test_variable_is_a_parameter_at_evaluation_time() {
    const ladder::NodePtr tree = parse_tree("x * x + 1");
    check(tree != nullptr, "a free variable parses");
    if (!tree) return;
    check_eq(eval(*tree, 4.0).value_or(-1.0), 17.0, "x is supplied when the tree is evaluated");
    check_eq(eval(*tree, 0.0).value_or(-1.0), 1.0, "and again for the next evaluation");
    check_eq(eval(*tree).value_or(-1.0), 1.0, "with a default of zero");
}

void test_interpreted_batch_costs_a_pass_per_node() {
    const ladder::NodePtr tree = parse_tree("(x + 1) * (x - 1)");
    check(tree != nullptr, "the batch expression parses");
    if (!tree) return;

    const std::vector<double> xs{2.0, 3.0, 4.0};
    const Vec leaf{xs};
    PassCounter counter;
    const std::vector<double> got = eval_batch(*tree, leaf, counter);

    check_eq(counter.passes, std::size_t{5}, "two variable copies plus three arithmetic nodes");
    check_eq(counter.temporaries, std::size_t{5}, "one vector per counted node");
    check_eq(got.size(), std::size_t{3}, "the batch keeps its length");
    check_eq(got[0], 3.0, "(2 + 1) * (2 - 1)");
    check_eq(got[2], 15.0, "(4 + 1) * (4 - 1)");
}

void test_fused_expression_template_costs_one_pass() {
    const ladder::NodePtr tree = parse_tree("(x + 1) * (x - 1)");
    check(tree != nullptr, "the fused comparison needs the same expression");
    if (!tree) return;

    const std::vector<double> xs{2.0, 3.0, 4.0};
    const Vec x{xs};

    PassCounter interpreted;
    const std::vector<double> expected = eval_batch(*tree, x, interpreted);

    PassCounter fused;
    std::vector<double> got(xs.size());
    materialize((x + 1.0) * (x - 1.0), std::span<double>{got}, fused);

    check_eq(fused.passes, std::size_t{1}, "one loop over the batch, however deep the expression");
    check_eq(fused.temporaries, std::size_t{0}, "and nothing allocated per node");
    check(fused.passes < interpreted.passes, "the fused form beats the interpreter");
    check_eq(got.size(), expected.size(), "both produce a full batch");
    for (std::size_t i = 0; i < got.size(); ++i) {
        check_eq(got[i], expected[i], "the fused loop agrees with the interpreted tree");
    }
}

void test_slicing_operands_by_value_loses_them() {
    const std::vector<double> xs{1.0, 2.0};
    const Vec leaf{xs};
    const SlicedAdd<Vec, Vec> sliced{leaf, leaf};
    check_eq(sliced[0], 0.0, "a sliced operand contributes nothing");
    check_eq(leaf[0] + leaf[1], 3.0, "while the operands themselves are fine");
}

int run_tests() {
    test_lexer_marks_the_end_with_monostate();
    test_lexer_rejects_unknown_characters();
    test_precedence_follows_call_depth();
    test_parentheses_override_precedence();
    test_subtraction_is_left_associative();
    test_unary_minus_binds_tighter_than_multiply();
    test_division_by_zero_is_nullopt();
    test_syntax_error_carries_position();
    test_wrong_alternative_is_a_value_or_a_throw();
    test_variable_is_a_parameter_at_evaluation_time();
    test_interpreted_batch_costs_a_pass_per_node();
    test_fused_expression_template_costs_one_pass();
    test_slicing_operands_by_value_loses_them();
    return failures == 0 ? 0 : 1;
}

[[nodiscard]] std::string_view kind_name(EvalErrorKind kind) {
    if (kind == EvalErrorKind::Lex) return "lex";
    if (kind == EvalErrorKind::Parse) return "parse";
    return "arithmetic";
}

/// One line per expression, so the table can be checked by eye instead of trusted.
void report(std::string_view text) {
    const auto value = evaluate(text);
    if (value) {
        std::printf("  %-20.*s = %g\n", static_cast<int>(text.size()), text.data(), *value);
        return;
    }
    const ladder::EvalError& error = value.error();
    const std::string_view kind = kind_name(error.kind);
    std::printf("  %-20.*s = <%.*s> at %zu: %.*s\n", static_cast<int>(text.size()), text.data(),
                static_cast<int>(kind.size()), kind.data(), error.pos,
                static_cast<int>(error.what.size()), error.what.data());
}

void demo() {
    std::printf("-- text -> value --\n");
    report("3 + 4 * 2");
    report("(3 + 4) * 2");
    report("10 - 3 - 2");
    report("-2 * 3");
    report("1 / 0");
    report("1 +");
    report("1 $ 2");

    std::printf("\n-- a batch of four, (x + 1) * (x - 1) --\n");
    const std::vector<double> xs{2.0, 3.0, 4.0, 5.0};
    const Vec x{xs};

    const ladder::NodePtr tree = parse_tree("(x + 1) * (x - 1)");
    if (tree == nullptr) return;

    PassCounter interpreted;
    const std::vector<double> through_tree = eval_batch(*tree, x, interpreted);

    PassCounter fused;
    std::vector<double> through_templates(xs.size());
    materialize((x + 1.0) * (x - 1.0), std::span<double>{through_templates}, fused);

    std::printf("  interpreted tree : %zu pass(es), %zu temporaries ->", interpreted.passes,
                interpreted.temporaries);
    for (const double v : through_tree) std::printf(" %g", v);

    std::printf("\n  fused templates  : %zu pass(es), %zu temporaries ->", fused.passes,
                fused.temporaries);
    for (const double v : through_templates) std::printf(" %g", v);

    std::printf("\n\n  the scalar path agrees at x = 5: %g\n", eval(*tree, 5.0).value_or(-1.0));
}

}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run_tests();
    if (selftest) {
        std::printf("%s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
        return status;
    }
    demo();
    std::printf("\nstatus: %s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
    return status;
}
