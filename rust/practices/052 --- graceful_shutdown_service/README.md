# 052 · Graceful shutdown of a worker system

A worker pool whose shutdown is **linearizable against submit**: every job a caller was told was *accepted* either
runs, panics, or is counted as dropped — never silently lost, never counted twice, never run without having been
accepted.

## Problem

- `WorkerPool::new(workers, policy)` — `Policy::Drain` finishes everything accepted; `Policy::Cancel` finishes what is
  in flight and drops the queue.
- `submit(job) -> Result<(), SubmitError>` — `Err(ShuttingDown)` means the job will never run, and the caller knows it.
- `request_stop()` — non-blocking; `ShutdownHandle` is the cloneable version a *job* may call.
- `shutdown(timeout) -> ShutdownReport` — waits up to `timeout`, then reports `accepted / completed / dropped / failed /
  timed_out`, with `is_accounted_for()` as the invariant.
- `stats()` — a mid-flight snapshot (`accepted, completed, dropped, failed, queued, in_flight`).

## Interface

```rust
pub enum Policy { Drain, Cancel }
pub enum SubmitError { ShuttingDown }
pub struct ShutdownReport { pub accepted: usize, pub completed: usize, pub dropped: usize, pub failed: usize, pub timed_out: bool }
pub struct Stats { pub accepted: usize, pub completed: usize, pub dropped: usize, pub failed: usize, pub queued: usize, pub in_flight: usize }
pub struct WorkerPool { /* … */ }
pub struct ShutdownHandle { /* clone + Send */ }

impl WorkerPool {
    fn new(workers: usize, policy: Policy) -> Self;
    fn submit<F: FnOnce() + Send + 'static>(&self, job: F) -> Result<(), SubmitError>;
    fn request_stop(&self);
    fn handle(&self) -> ShutdownHandle;          // non-blocking; safe inside a job
    fn stats(&self) -> Stats;
    fn shutdown(self, timeout: Duration) -> ShutdownReport;
}
impl ShutdownHandle { fn request_stop(&self); fn is_stopping(&self) -> bool; }
impl ShutdownReport { fn is_accounted_for(&self) -> bool; }
```

## Why this design

1. **One mutex decides `accepting` and the queue, so submit vs shutdown is a single step.** `submit` reads `accepting`
   and pushes under the same lock `request_stop` takes to clear it. The alternative — an `AtomicBool` flag checked
   *before* taking the queue lock — has a window where submit reads `true`, shutdown sets `false` and drains, and the
   job lands in a queue nobody will ever read. That bug is invisible in a fast test and fatal in production, which is
   why the property is asserted by a four-thread race test (`accepted == completed + dropped + failed`, and
   `callers' accepted == pool's accepted`).
2. **`Drain` and `Cancel` are both "graceful"; only the deadline differs.** A service shutting down to redeploy wants
   its queue finished; a service on a hard timeout wants the queue *counted and dropped*. Making the policy explicit
   means the queue's fate is chosen once, not re-litigated per call site.
3. **`ShutdownHandle` exists to make one specific deadlock unrepresentable.** A job that calls `shutdown()` blocks
   waiting for its own worker thread to exit — a self-deadlock that only shows up under load. The handle can only
   `request_stop()`, which never blocks, so the wrong call is not available.
4. **A panic is an outcome, not a lost job.** Each job runs under `catch_unwind`; a panicking job increments `failed`
   and the worker retires normally. Without it, one bad job leaves `running` above zero forever and every subsequent
   shutdown times out — which is how a "graceful" shutdown becomes a `SIGKILL`.
5. **The supervisor's wait is bounded and `timed_out` is reported.** A job stuck in a syscall cannot be joined on our
   schedule, so on timeout the pool detaches its handles instead of hanging the process; a timeout is data the caller
   can log and act on, not a panic.
6. **`request_stop` is idempotent.** Double-stopping with `Cancel` must not count the same queued jobs twice — the
   drop counter is incremented once, inside the `if !stopping` branch, and a test asserts `dropped == 2` after two
   `request_stop` calls.
7. **`Drop` drains.** A pool dropped without `shutdown` still stops and joins, so a forgotten call leaks no threads;
   the only exception is the deliberate detach after a timeout.

## Complexity

| operation | time | space |
|---|---|---|
| `submit` | O(1) amortised | O(1) per job |
| worker `next_job` / `finish_one` | O(1) | O(1) |
| `request_stop` (`Cancel`) | O(queued) — the queue is cleared and counted | frees the queue |
| `shutdown` | O(workers) joins + the wait, bounded by `timeout` | O(1) |

Contention is one mutex around a `VecDeque` push/pop; the job bodies run outside it (the lock is dropped before `job()`,
which the borrow checker enforces: the job is moved out of `Inner`).

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `AtomicBool accepting` checked outside the queue lock | a job accepted during shutdown sits in a queue nobody reads | `every_accepted_job_is_accounted_for_while_shutdown_races_submitters` |
| Stopping without a policy | the queue's fate is decided per call site, and half of them are wrong | `Policy` + `cancel_finishes_the_in_flight_job_and_drops_the_queue` |
| `shutdown()` called from inside a job | self-deadlock: the worker waits for its own thread | `a_job_may_request_stop_without_deadlocking_itself` |
| No `catch_unwind` around a job | one panic leaves `running > 0` and every later shutdown times out | `a_panicking_job_is_counted_as_failed_and_the_worker_survives` |
| An unbounded supervisor wait | a job stuck in a syscall hangs the whole process | `a_stuck_job_times_out_instead_of_hanging_the_process` |
| Counting the drop in `request_stop` unconditionally | a second stop call doubles `dropped` and breaks the invariant | `a_double_stop_request_does_not_drop_jobs_twice` |
| Treating a queued job as in flight | `Cancel` reports jobs as finished that never ran | the demo: submit, *wait until started*, then stop |
| `Drop` that only sets a flag | the process exits with workers mid-job | `Drop` drains and joins |

## Follow-ups

- **Signal handling**: `SIGTERM` then `SIGINT` → "drain, then cancel" is the two-phase policy every container runtime
  wants. `signal_hook` is the crate for it and is not in this offline cache, so the demo calls `request_stop` by hand.
- **`tokio::sync::Semaphore` / `CancellationToken`**: item `051` already shows the async permit; `CancellationToken`
  from `tokio-util` is the idiomatic replacement for `ShutdownHandle` once cancellation must propagate into `.await`.
- **A job that ignores the stop request**: cooperative cancellation needs the job to check a token; this pool cannot
  interrupt one, which is why `timed_out` exists instead of a `force_kill`.
- **Poisoned mutex**: every lock uses `.expect("pool mutex poisoned")`. Jobs run outside the lock, so a job panic does
  not poison it — but a panic *inside* `next_job`/`finish_one` would, and a recovery path is not attempted on purpose.

## Drills

**D04 · Shutdown and cancellation; S10 · Threads and channels.** Exercise: change the race test to `Policy::Drain` and
predict the result before running it — with `Drain`, `dropped` is always 0, so the invariant becomes
`accepted == completed + failed`. Then replace the `AtomicBool` in `submit` with a pre-lock check and watch the race
test fail (or, more honestly, *not* fail for several runs — that is the lesson about tests that pin a race).

## Provenance

Refactored from the `system_backend_prep` sketch (item 057 draws on the same crate): its worker threads looped over a
ring buffer and stopped when the process exited, with no stop flag, no queue accounting and no test that exercised a
shutdown at all — the ring tests only covered the ring. This item keeps the pool-of-workers shape and adds the
`accepting`/`stopping` state machine, the `Drain`/`Cancel` policy, the `ShutdownHandle`, the per-job `catch_unwind`, the
bounded `shutdown` with its report, and the nine tests — including the four-thread race that makes the accounting
claim checkable.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
