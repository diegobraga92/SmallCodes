# 010 — Recursive-descent expression evaluator

**Level:** 3/5 (intermediate) · **Time:** 45 min · **Topics:** `parsing`, `recursion`

## Problem

Tokenise and evaluate integer arithmetic with correct `*`/`/` precedence over `+`/`-`, parentheses, unary minus, and strict error reporting.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/010 --- expression_evaluator"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
