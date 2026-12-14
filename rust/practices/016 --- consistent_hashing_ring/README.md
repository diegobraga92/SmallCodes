# 016 — Consistent hashing ring

**Level:** 4/5 (advanced) · **Time:** 45 min · **Topics:** `hashing`, `distributed`

## Problem

Place nodes at many virtual points on a hash circle and map keys clockwise, so adding a node only remaps a fraction of keys.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/016 --- consistent_hashing_ring"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
