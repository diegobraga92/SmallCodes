# 003 — Expiring cache with a deterministic clock

**Level:** 3/5 (intermediate) · **Time:** 35 min · **Topics:** `caching`, `ttl`, `generics`

## Problem

A generic `TtlCache` that takes an explicit integer clock, so expiry, purging and survival are all testable to the exact tick.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/003 --- ttl_cache"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
