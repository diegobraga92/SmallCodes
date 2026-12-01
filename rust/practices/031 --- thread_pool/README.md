# 031 — Thread pool

## Problem

A fixed set of worker threads pulling jobs from a channel. The happy path is thirty lines; the
item is the three failure modes — a pool with no workers, a job that panics, and a pool that
must not hang on drop.

## Interface

```rust
ThreadPool::new(size)          // panics on 0
.size() -> usize
.execute<F: FnOnce() + Send + 'static>(&self, job)
impl Drop                      // closes the channel, joins every worker
```

## Why this design

1. **`Option<Sender>` so `Drop` can close the channel first.** Dropping the sender is what ends
   each worker's `recv` loop; only then can `join` return. Leave the sender alive and `Drop`
   blocks forever — the classic "my program hangs on exit" thread-pool bug.
2. **The queue mutex is scoped to the `recv`, not to the job.** Written as
   `while let Ok(job) = guard.recv()`, the guard temporary lives to the end of the loop body, so
   the worker holds the queue lock *while running the job* — and any job that waits for another
   job (a barrier, a nested submit) deadlocks the pool. The concurrency test found this on the
   first run; the explicit block around `recv` is the fix.
3. **`catch_unwind` around each job, with `AssertUnwindSafe` justified.** Without it a panicking
   job kills its worker and the pool silently shrinks; worse, `Drop`'s `join` then re-raises the
   panic while unwinding, which aborts the process. Asserting unwind safety is sound here because
   the job is consumed and all shared state sits behind the queue mutex.
4. **`new(0)` panics.** A pool with no workers accepts jobs and never runs them: a hang with no
   error message. Failing at construction is the only honest option short of a `Result`.
5. **Named worker threads.** `worker-2` in a panic message is worth the one `thread::Builder`
   call over `thread::spawn`.

## Complexity

| | |
|---|---|
| `execute` | O(1) — one channel send |
| job dispatch | O(1) per job, contended by the queue mutex |
| space | O(size) threads + O(queued jobs) |

The unbounded channel is the scaling limit: a producer faster than the pool grows memory without
bound, which is why real pools take a bounded queue (item `030`) or a rejection policy.

## What breaks

- **A panicking job, unguarded.** The worker dies, `size` is a lie, and `Drop` may abort the
  process. Covered by `a_panicking_job_does_not_kill_the_worker`.
- **Holding the queue mutex while running jobs.** One job that waits on another deadlocks the
  whole pool — this was a real bug in the first version of this file.
- **`new(0)`.** Jobs queue and never run; nothing reports it.
- **Unbounded queue.** No backpressure: `execute` never fails and never blocks, so an overloaded
  pool becomes an OOM instead of a slow response.
- **`execute` after shutdown.** The `expect` panics; the alternative — silently dropping the job
  — hides a lifetime bug at the call site.
- **`'static` bound.** Jobs cannot borrow stack data, which is what forces `Arc` clones into every
  closure. Scoped threads (`std::thread::scope`) remove both the `Arc` and the pool, at the cost
  of a lifetime per job.
- **No fairness or priority.** Jobs are FIFO across workers; a long job delays everything behind
  it, and there is no way to say "these must run first".

## Follow-ups

1. **Bounded queue + rejection policy** (`try_execute -> Result<(), Job>`), reusing item `030`
   so an overloaded pool reports backpressure instead of growing.
2. **Graceful shutdown with a timeout** — `shutdown(Duration)` that stops accepting, waits for
   in-flight jobs, and reports the ones that did not finish.
3. **`num_cpus` sizing and a `Builder`** so the pool can be configured from a config file rather
   than a literal.
4. **A `rayon`-style work-stealing pool** (per-worker deque, stealing rather than one shared
   channel), plus a benchmark against this version — the standard "what would you do at scale"
   answer.

## Drills

[`D02`](../../README.md#d02--thread-pool-with-graceful-shutdown) and
[`X03`](../../README.md#x03--contention-migration-with-measurements) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original was 103 lines: a correct textbook pool, one `println!`-and-`assert` block, a
sleep-based "parallel demo", and the guard-held-across-the-body bug that would deadlock on any
job that waits for another. It now has `size`, explicit queue-guard scoping, panic containment,
named workers, `new(0)` rejection, and six tests including a barrier test that only passes if two
workers genuinely run at once.
