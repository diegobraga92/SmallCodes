# 018 — Expression evaluator (`3 + 4 * 2`)

## Problem

Evaluate integer arithmetic written as text, respecting precedence, associativity, unary minus
and parentheses, and report *where* the input is wrong instead of panicking. The classic
three-stage exercise (lex → parse → evaluate) done with one stage folded away.

## Interface

```rust
pub fn evaluate(input: &str) -> Result<i64, EvalError>;

pub enum EvalError {
    UnexpectedChar { ch: char, offset: usize },
    NumberTooLarge { offset: usize },
    UnexpectedToken { offset: usize },
    UnexpectedEnd,
    UnclosedParen { offset: usize },
    ExpectedClose { offset: usize },
    TrailingToken { offset: usize },
    DivisionByZero { offset: usize },
    Overflow { operation: &'static str, offset: usize },
}
```

`EvalError` is `Copy + PartialEq` (tests compare it) and implements `Display` + `Error`.

## Why this design

1. **Evaluate while parsing — no AST.** There are no variables and no re-evaluation, so a tree
   would exist only to be walked once. The grammar is small enough that every rule fits in one
   function, and the saving is real: no `enum Node`, no arena, no second traversal. What is
   lost is any optimisation pass — an AST is the price of constant folding, and this item
   deliberately does not pay it.
2. **Precedence *is* the call graph.** `expression → term → factor` encodes the table in the
   structure: `*` can only be reached through `term`, so it binds tighter than `+` for free.
   The alternative — parse everything, then resolve precedence — needs an explicit
   precedence-climbing table and is what you would do for 10 operators, not 4.
3. **Errors carry byte offsets.** Every token remembers where it started, so `3 $ 4` says
   `byte 2` rather than "invalid input". This is the difference between a diagnostic a user can
   act on and one that makes them count characters. Positions come from `char_indices`, never
   from a counter, so they stay correct for multi-byte input.
4. **Checked arithmetic everywhere.** `i64::MAX + 1` is an `Overflow` error, not a wrap (silent
   wrong answer) and not a panic (usually a crash in release). `checked_div` is used after an
   explicit zero check so that `1/0` (a user error) is distinguishable from `i64::MIN / -1`
   (an overflow).
5. **A complete parse must consume every token.** Otherwise `1 2` evaluates to `1` and the
   `2` disappears — the kind of bug that survives casual testing and is caught by
   `a_table_of_expressions…` only because the error cases are tested explicitly.

## Complexity

| stage | cost |
|---|---|
| lex | O(n) over bytes, one `Vec<Token>` |
| parse | O(tokens), O(parenthesis depth) stack |
| arithmetic | O(1), all `checked_*` |

## What breaks

- **`i64::MIN` is not expressible.** `-9223372036854775808` lexes `9223372036854775808`, which
  does not fit in `i64`, so it fails with `NumberTooLarge` at byte 1. Fixing it needs the
  lexer to know about the sign, i.e. a context-sensitive lexer — out of scope for this box.
- **Deep nesting recurses.** 10 000 `(` will overflow the stack; a production parser uses an
  explicit stack or a depth limit.
- **Integers only.** No floats, no exponent, no `%`, no variables. `7 / 2` is `3` — truncation
  toward zero, matching Rust's integer division, not floor division.
- **Whitespace is not significant**, so `1 2` is a trailing-token error rather than an
  implicit multiply.

## Drills

[`W10`](../../README.md#w10--iterator-laziness-and-its-cost) in
[§5](../../README.md#5-theory-drills).

## Provenance

New item for the `45–60 min` box. The seed was a `split`-based one-liner that handled only
`a + b`; this is a full lexer/parser pair with a nine-variant error type and ten tests covering
precedence, associativity, unary minus, offsets, and both overflow directions.
