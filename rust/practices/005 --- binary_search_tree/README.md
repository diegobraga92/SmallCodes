# 005 — Generic binary search tree and iterator

**Level:** 3/5 (intermediate) · **Time:** 45 min · **Topics:** `trees`, `iterators`, `generics`

## Problem

A generic `Ord` BST with insert/contains and an in-order iterator built on an explicit stack, yielding borrowed values in sorted order.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/005 --- binary_search_tree"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
