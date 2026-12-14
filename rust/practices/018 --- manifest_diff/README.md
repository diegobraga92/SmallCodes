# 018 — Backup manifest diff

**Level:** 4/5 (advanced) · **Time:** 35 min · **Topics:** `diff`, `hashing`

## Problem

Diff two manifests of `(path, hash)` entries into added, removed and modified sets, with order-independent, sorted output.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/018 --- manifest_diff"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
