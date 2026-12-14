# 009 — Bounded-memory streaming deduplication

**Level:** 4/5 (advanced) · **Time:** 40 min · **Topics:** `hashing`, `bloom-filter`, `streaming`

## Problem

A Bloom filter (fixed bits, double-hashing) and a deduplicator that reports first-seen keys in bounded memory, with no false negatives.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/009 --- streaming_deduplicator"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
