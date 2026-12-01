# 022 · Expression evaluator

Arithmetic over text, and the same arithmetic over a whole array. The first half is the drill's
`variant` + `optional` calculator; the second is the drill's expression templates. They share one
grammar, and the second exists because the first is measurably wasteful when the input is a batch.

## Problem

Parse and evaluate a small infix language: numbers, the variable `x`, `+ - * /`, unary signs and
parentheses.

```
   "3 + 4 * 2"   ->  11        (precedence)
   "(3 + 4) * 2" ->  14        (parentheses)
   "10 - 3 - 2"  ->  5         (left associativity)
   "-2 * 3"      ->  -6        (unary binds tighter)
   "1 / 0"       ->  no value  (arithmetic failure)
   "1 +"         ->  error at byte 3: unexpected end of input
   "1 $ 2"       ->  error at byte 2: unexpected character
```

Then, given a tree, evaluate it over a batch of inputs: `(x + 1) * (x - 1)` at `[2, 3, 4, 5]`
gives `[3, 8, 15, 24]` -- once by walking the tree per node, once by a fused expression template.
The two must agree on every element, and the pass counts must not.

## Interface

```cpp
namespace ladder {

using Token = std::variant<double, char, std::monostate>;   // number, operator/x/paren, end
struct Lexed { Token token; std::size_t pos; };

std::expected<std::vector<Lexed>, std::size_t> lex(std::string_view text);

struct Literal  { double value; };
struct Variable {};
struct Unary    { char op; std::unique_ptr<Node> operand; };
struct Binary   { char op; std::unique_ptr<Node> lhs, rhs; };
struct Node     { std::variant<Literal, Variable, Unary, Binary> kind; };

class Parser {                       // precedence by call depth
    std::expected<std::unique_ptr<Node>, ParseError> parse();
};

using Value = std::optional<double>;                 // arithmetic failure is a value
Value eval(const Node& node, double at = 0.0);

enum class EvalErrorKind { Lex, Parse, Arithmetic }; // user input failure is a diagnosis
struct EvalError { EvalErrorKind kind; std::size_t pos; std::string_view what; };
std::expected<double, EvalError> evaluate(std::string_view text);

// ---- the batch half -------------------------------------------------------
struct PassCounter { std::size_t passes = 0; std::size_t temporaries = 0; };
struct Vec : VecExpr<Vec> { std::span<const double> data; };

std::vector<double> eval_batch(const Node&, const Vec&, PassCounter&);   // one loop per node

template <char Op, class A, class B> struct VecBinary;   // operands held by const&
template <char Op, class A>          struct VecScalar;   // scalar held by value

template <class E> void materialize(const E& expr, std::span<double> out, PassCounter&);

}  // namespace ladder
```

## Why this design

1. **The token set is a variant, because it is closed.** Three alternatives and no behaviour of their
   own: a variant costs one index byte, needs no allocation, and makes `std::visit` exhaustive.
   A class hierarchy would buy open extension nobody asked for and cost a vtable plus a `unique_ptr`
   per token.
2. **`monostate` is the end marker, not a special case.** The lexer always appends one, so `at_end()`
   is a `holds_alternative` check and the parser never indexes past the end. The alternative is a
   separate `bool finished` threaded through the parser -- the same information kept twice.
3. **Precedence is call depth.** `parse_sum` calls `parse_product` calls `parse_unary` calls
   `parse_atom`. Associativity is the `while` loop at each level: `10 - 3 - 2` folds left because
   the loop keeps absorbing `- <product>` into an already-built left node. No precedence table
   exists, so no precedence table can disagree with the grammar.
4. **Unary signs bind tighter than multiplication and are right-recursive.** `-2 * 3` is
   `(-2) * 3`, and `--3` is legal because `parse_unary` calls itself. Placing unary *below*
   `parse_product` makes `-2 * 3` into `-(2 * 3)`; that happens to give the same number for `*`, and
   silently different ones once `-` and `/` mix.
5. **Division by zero returns `nullopt` and poisons its parents.** The `Binary` case tests the
   divisor before dividing and returns `nullopt`; every parent then returns `nullopt` too. Only the
   division that failed produces the failure, and no `inf`/`NaN` enters the result. `0 / 5` stays
   `0`, because a zero *numerator* is not a zero divisor.
6. **Two failure types, because they are two different things.** `std::expected<_, EvalError>` for
   anything a user typed (recoverable, needs a position); `std::optional<double>` inside `eval` for
   arithmetic (there is nothing to report beyond "no value"). Collapsing them loses the position;
   throwing loses the ability to ask "is this expression valid?" without a `try`.
7. **The parser owns no memory policy.** It returns `unique_ptr<Node>` inside an `expected`, and the
   tests' `parse_tree()` helper is the only place that unwraps it. `parse()` also rejects trailing
   input, which is how `"1 2"` fails instead of quietly evaluating to `1`.
8. **`std::visit` over `overloaded` is the point of the variant AST.** There is no `default` branch
   in the visitor: adding a `Modulo` alternative breaks the evaluator and the interpreter at compile
   time instead of returning garbage at run time.
9. **The batch interpreter is deliberately naive.** One loop per node, one `std::vector` per node:
   `(x + 1) * (x - 1)` costs five passes and five allocations *because it has five counted nodes*,
   independent of how long the batch is. That is the honest baseline the second half beats.
10. **Expression templates hold operands by `const&`, and scalars by value.** `VecBinary` stores
    `const A& a, const B& b`, so `(x + 1.0) * (x - 1.0)` is a tree of references and `materialize`
    walks it once. `VecScalar` stores the scalar by value because `1.0` is a temporary that would
    dangle; storing a whole *operand* by value instead of by reference is the drill's break, and it
    is demonstrated as slicing.
11. **The CRTP base is what makes the operators generic.** `operator+(const VecExpr<A>&, const
    VecExpr<B>&)` accepts a leaf and a node without a `variant`, and deduction from a derived class
    to `VecExpr<A>` is what lets `Vec` be passed where an expression is expected.
12. **No `-ffast-math`, no intrinsics, no library.** Everything is standard C++23, so the pass counts
    are a property of the code rather than of an optimiser setting.

## Complexity

| operation | time | space |
|---|---|---|
| `lex(text)` | O(n) | O(n) tokens, 24 bytes each on x86-64 |
| `parse()` | O(n) | O(n) nodes, one allocation per node |
| `eval(node)` | O(nodes), O(1) per node | O(depth) recursion |
| `eval_batch(node, x)` | O(nodes × N) — 5 passes for `(x+1)*(x-1)` | 5 temporaries of N doubles |
| `materialize(expr, out)` | O(N) — one pass at any depth | O(1) beyond the caller's `out` |

For a batch of `N` and `(x+1)*(x-1)`: the interpreter is 5N element operations and 5 vectors; the
fused form is N writes and 0 vectors. Memory traffic, not arithmetic, is the difference.

## What breaks

Each row names the test that pins it; run `ctest` or `./expression_evaluator --selftest` to see them
enforced.

| break | symptom | pinned by |
|---|---|---|
| Unary parsed below `parse_product` | `-2 * 3` becomes `-(2 * 3)`: right by accident for `*`, wrong once `/` mixes with `-` | `test_unary_minus_binds_tighter_than_multiply` |
| A right-associative loop (`lhs = rhs op lhs`) | `10 - 3 - 2` evaluates to `9` | `test_subtraction_is_left_associative` |
| No trailing-input check | `"1 2"` evaluates to `1`; the second number disappears | `test_syntax_error_carries_position` |
| `std::get<double>` on a `char` token | throws `std::bad_variant_access` where a diagnostic was expected | `test_wrong_alternative_is_a_value_or_a_throw` |
| Division by zero returning `inf` | `2 * (1/0)` yields `inf`, which then flows onward as an ordinary number | `test_division_by_zero_is_nullopt` |
| No end marker | `parse_atom` indexes one past the token vector | `test_lexer_marks_the_end_with_monostate` |
| Storing an operand by value | sliced to a non-virtual base with no elements: compiles, evaluates to zeros | `test_slicing_operands_by_value_loses_them` |
| Keeping a fused expression in a named variable | `auto e = x + 1.0;` dangles when the statement ends — the node holds `const&` to a temporary | not testable without UB; `materialize` takes the expression in the same full expression |
| A proxy-returning leaf (`vector<bool>`-style) | `VecBinary`'s `const double lhs = a[i]` copy-converts per element instead of reading a register | design note: `Vec::operator[]` returns `double` by value |

## Drills

**S02 · `variant` + `optional` calculator.** `Token` is `std::variant<double, char, std::monostate>`
and `Node` is a variant of four node kinds; the evaluator is one `std::visit` over the `overloaded`
helper; division returns `std::optional<double>`. The drill's acceptance case is
`"3 + 4 * 2" == 11` and `1/0 == std::nullopt`, both asserted, together with the break it asks for:
`std::get<char>` on a number throws, `std::get_if` returns `nullptr`, and the test proves both.

**D13 · Expression templates.** `VecBinary` / `VecScalar` are the drill's `VecBinaryOp` /
`VecScalarOp`; `materialize` is the only place that evaluates them, and `PassCounter` is the counter
the drill insists on. The acceptance case — "1 pass for the expression version and N for the naive
chained version" — is `fused.passes == 1` versus `interpreted.passes == 5` for a five-node
expression, with element-wise equality of the results as the correctness half. The drill's break
(operands by value) is the `SlicedBase` / `SlicedAdd` pair in the test section.

## Provenance

`action = new`, no seed snippet: the manifest row reserves no source file, and the two drills point
at `refreshers/12_modern_utilities.cpp` (the `overloaded` helper and `monostate` discussion) and
`refreshers/23_advanced_templates.cpp` (a `VecBinaryOp` / `VecScalarOp` sketch) as *reading*, not as
code to move. The grammar, the `expected`-based diagnostics, the `PassCounter` accounting and the
interpreter-versus-fused comparison are written for this item.
