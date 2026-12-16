# 032 — Async timeout and cancellation

**Time:** 45 min · **Topics:** tokio timeout, `select!`, `watch`, cancellation safety

## Problem

Implement three small async primitives in `src/lib.rs` that demonstrate
timeouts, cooperative cancellation and shutdown.

Required public API:

```rust
pub async fn with_timeout<F: Future>(future: F, ms: u64) -> Option<F::Output>;
pub async fn sleep_cancellable(ms: u64, cancel: watch::Receiver<bool>) -> bool;
pub async fn run_until_shutdown<F, T>(work: F, cancel: watch::Receiver<bool>) -> Option<T>
where
    F: Future<Output = T>;
```

Semantics:

- `with_timeout` returns `Some(output)` if the future completes within `ms`
  milliseconds, otherwise `None`. On timeout the future is dropped, running
  its destructors.
- `sleep_cancellable` sleeps for `ms` milliseconds and returns `true` when the
  sleep completes. It returns `false` if the watch flag is already `true`,
  becomes `true` while sleeping, or the sender is dropped. Cancellation must
  win ties (`select!` with `biased;`) and an already-cancelled call must not
  wait.
- `run_until_shutdown` returns `Some(value)` if `work` completes first, or
  `None` when the watch flag becomes `true` / the sender is dropped. Use a
  biased `select!` so shutdown is checked before polling work. Dropping the
  losing future is the cancellation mechanism.

## Follow-ups

- What code does *not* run when a future is dropped mid-await?
- What makes a future cancellation-safe? Which `tokio` primitives are not?
- Why might `tokio::spawn` + abort behave differently from dropping a future
  in a `select!`?
- Where do timeouts belong in a layered service: per request, per dependency
  call, or both?

## Run

```sh
cd "rust/practices/032 --- async_cancellation"
cargo test --offline
```

## Reference

The reference implementation and its tests live in `solution/`; attempt the exercise before looking at them.
