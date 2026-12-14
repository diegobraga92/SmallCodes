# 019 — Length-prefixed TCP framing

**Level:** 4/5 (advanced) · **Time:** 45 min · **Topics:** `framing`, `protocol`, `tcp`

## Problem

Frame a byte stream with a big-endian length prefix, decode every complete frame while tolerating a partial tail, and queue messages in a FIFO mailbox.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/019 --- tcp_framing_server"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
