# 050 — Async worker pool with bounded concurrency

## Problem

Count the lines in many files, concurrently, with a cap on how many run at once — and report
per-file success or failure. Each of the three pieces (`spawn_blocking`, `JoinSet`, `Semaphore`)
is a question in its own right.

## Interface

```rust
process_file(path: &str) -> Result<usize, String>              // error names the path
process_all_files(paths: Vec<String>, max_concurrency: usize)
    -> Vec<(String, Result<usize, String>)>                    // completion order
```

## Why this design

1. **`spawn_blocking` for the file read, and *only* for the file read.** `std::fs` blocks, and a
   blocked reactor thread stalls every other task scheduled on it. The original wrapped the
   cheap part — counting lines in a `String` already in memory — in a second `spawn_blocking`
   with an artificial `sleep(10 ms)`, buying a thread hop and a scheduler round trip for nothing.
2. **`JoinSet` owns the tasks.** `while let Some(joined) = set.join_next()` gives back
   `Result<Result<usize, String>, JoinError>`, so a task that *panics* becomes a value instead of
   taking the process down — and the caller still gets one result per input. `futures::join_all`
   would lose the panic-to-value conversion; a hand-rolled `Vec<JoinHandle>` would need manual
   polling.
3. **A `Semaphore` permit acquired *before* spawning.** That is backpressure: at most
   `max_concurrency` tasks exist, so memory is bounded by `max × file size` and the caller slows
   down when the pool is saturated. Acquiring inside the task (the common alternative) spawns all
   `n` tasks immediately and lets them queue on the semaphore — simpler, but for a million files
   it is a million live futures.
4. **The result carries its path.** Tasks finish in whatever order they finish, so a bare
   `Result<usize, String>` cannot be attributed to an input. The original returned exactly that
   and printed `[3] error`, leaving the operator to guess which file failed.

## Complexity

| | |
|---|---|
| per file | O(bytes) I/O + O(bytes) line scan |
| concurrency | at most `max_concurrency` in flight |
| memory | O(max × largest file) — a consequence of the permit placement |

## What breaks

- **Blocking calls on the reactor.** `std::fs::read_to_string` directly inside the async task
  blocks a worker thread; with enough tasks, the runtime stops making progress. This is the
  classic first bug in async Rust.
- **The blocking pool has its own limit.** `spawn_blocking` threads are capped (512 by default)
  and are *not* governed by the semaphore here: `max_concurrency` limits tasks, and each task
  uses at most one blocking slot, which is why the two limits do not fight.
- **Cancellation.** Dropping the `JoinSet` aborts the tasks; in-flight blocking work is not
  cancellable at all (the read finishes and the result is discarded). A timeout per file needs
  `tokio::time::timeout` around the read *and* an acceptance that the blocking thread keeps going.
- **A panicking task.** Reported as `JoinError` with a placeholder path — the count is preserved,
  but the panicking task's real path is lost inside the `JoinError`.
- **Unbounded file size.** Each task reads a whole file into memory; a 4 GB file is a 4 GB
  allocation regardless of `max_concurrency`.
- **No ordering guarantee.** Results are completion-ordered by design; a caller that needs input
  order must collect into a map keyed by path.

## Follow-ups

1. **Per-file timeout** (`tokio::time::timeout` around `spawn_blocking`) plus a test that a
   hanging read is reported rather than awaited forever.
2. **`max_concurrency` from `num_cpus`/config** and a `Builder`-style constructor, instead of a
   literal in `main`.
3. **Streaming results** (`impl Stream<Item = (String, Result<usize, String>)>`) so a caller can
   start consuming before every task finishes — the natural next step past a `Vec`.
4. **A bounded work queue** (item `030`) in front of the pool, which is the shape you need when
   the producer is unbounded and the consumer must not be flooded.

## Drills

[`S09`](../../README.md#s09--tokio-tasks-spawn-join-select) and
[`D03`](../../README.md#d03--tokio-joinset-backpressure-cancellation) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original was 79 lines: `spawn_blocking` around a `sleep(10 ms)` "simulation", results that
dropped the path, a hard-coded concurrency of 4, and no tests. It now separates the blocking read
from the cheap CPU work, carries the path through both success and failure, takes the bound as a
parameter, and has seven `#[tokio::test]`s including "every path appears exactly once" and a
serial run with `max_concurrency = 1`.
