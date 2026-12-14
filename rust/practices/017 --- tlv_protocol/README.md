# 017 — TLV binary protocol

**Level:** 4/5 (advanced) · **Time:** 40 min · **Topics:** `binary`, `protocol`, `encoding`

## Problem

Encode and strictly decode Type-Length-Value records, rejecting truncated or oversized input instead of reading past the buffer.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/017 --- tlv_protocol"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
