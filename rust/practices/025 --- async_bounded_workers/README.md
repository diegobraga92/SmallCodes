# 025 — Async bounded workers and shutdown

**Time:** 45 min · **Topics:** tokio, semaphore, select, channels, cancellation

## Problem

Implement two patterns in `src/lib.rs` with Tokio:

1. `run_jobs(jobs, limit, scale)`: spawn a task per job, but bound concurrent
   work with `Semaphore`. Each task acquires a permit, computes `job * scale`,
   and releases the permit when it finishes. Return the sum of all results.
2. `drain_until_shutdown(rx, shutdown)`: consume `mpsc::Receiver<u64>` until the
   sender closes or a `watch::Receiver<bool>` flips to `true`, summing values
   seen. Use `tokio::select!` so neither branch blocks the other.

Do not use `spawn_blocking` or threads; this is pure async composition.

## Follow-ups

- What happens if `limit` is 0? Should `run_jobs` panic or return early?
- Which `select!` branch is cancellation-safe, and why does that matter for
  `mpsc::Receiver::recv`?
- How would you add `tokio::time::timeout` around a job or around the drain?

## Run

```sh
cd "rust/practices/025 --- async_bounded_workers"
cargo test --offline
```

## Reference

The reference implementation and its tests live in `solution/`; attempt the exercise before looking at them.
