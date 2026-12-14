# 024 — An HTTP client trait and its mock

**Level:** 3/5 (intermediate) · **Time:** 35 min · **Topics:** `traits`, `testing`, `http`

## Problem

Depend on an `HttpClient` trait rather than a concrete client, drive logic through an in-memory `MockClient`, and prove the seam with a second implementation.

## Exercise

Implement the library in `src/lib.rs`. The reference implementation and its
full test suite live in `solution/`; use `solution/` only to check your work
after attempting the task yourself.

## Run

```sh
cd "rust/practices/024 --- http_client_trait"
cargo test --offline                 # your implementation (add your own tests)
cd solution && cargo test --offline  # reference implementation checks
```
