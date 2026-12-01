# 051 · Async job runner with Semaphore

Bounded concurrency for async work: a `tokio::sync::Semaphore` whose permit is an RAII guard, plus counters that prove
the bound was respected. The item is about what a permit does when a job fails or panics — which is the difference
between a limiter and a leak.

## Problem

- `JobRunner::new(max_concurrent)`; `run(job)` awaits a permit, runs the job, releases it however the job ends.
- A job is a closure returning a future: `F: FnOnce() -> Fut`, `Fut: Future<Output = Result<T, E>>`.
- `available()`, `max_concurrent()`, `stats()` → started / completed / failed / in_flight / peak_in_flight.
- `max_concurrent == 0` panics at construction: a semaphore with no permits parks every job forever.

## Interface

```rust
pub struct RunnerStats { /* atomics */ }
pub struct StatsSnapshot { pub started: u64, pub completed: u64, pub failed: u64,
                           pub in_flight: usize, pub peak_in_flight: usize }

impl JobRunner {
    pub fn new(max_concurrent: usize) -> Self;
    pub async fn run<T, E, F, Fut>(&self, job: F) -> Result<T, E>
    where F: FnOnce() -> Fut, Fut: Future<Output = Result<T, E>>;
    pub fn available(&self) -> usize;
    pub fn max_concurrent(&self) -> usize;
    pub fn stats(&self) -> StatsSnapshot;
    pub fn stats_handle(&self) -> Arc<RunnerStats>;
}
```

## Why this design

1. **The permit is an RAII guard, and that is the entire correctness argument.** `acquire()` hands back a permit whose
   `Drop` releases it, so a job that returns early with `?`, returns an `Err`, or **panics** cannot leak capacity.
   A hand-rolled `in_flight += 1; …; in_flight -= 1` leaks on exactly those paths. `a_panicking_job_releases_its_permit`
   is the test that makes the difference visible: the job explodes, the task is cancelled, the permit is dropped, and
   the runner still accepts work.
2. **`acquire().await` instead of a spinning loop.** `while in_flight >= max { yield_now().await }` burns CPU and can
   starve the very tasks that would free a slot. A semaphore parks the task and wakes it exactly once when a permit is
   released — invisible in a two-job test, decisive at ten thousand.
3. **Bounded concurrency is load shedding, not a performance tweak.** "Run these 100 000 jobs" without a limit means
   100 000 in-flight connections and an OOM; with `max_concurrent = 32` the work proceeds at the rate the dependency
   can absorb. The runner therefore *waits* instead of rejecting, which is right for a worker; `try_run` is the
   reject-fast variant, in the follow-ups.
4. **The counters are separate from the limiter, and the peak is recorded.** `peak_in_flight` is what lets a test
   assert "the bound was respected" (rather than trusting the semaphore's own bookkeeping) and what an operator
   graphs. A limiter whose behaviour cannot be observed in production is a limiter nobody will trust.
5. **A generic closure, not a boxed future.** `F: FnOnce() -> Fut` monomorphises and the runner never names the
   future's type. `Send` is left to the caller: `spawn` needs it, `join_all` inside one task does not, and forcing it
   here would rule out the second case for no benefit.
6. **`max_concurrent == 0` panics.** A zero-permit semaphore makes every `run` await forever: a liveness bug that must
   fail at startup, not under load at 3 a.m. The panic message says what to fix.
7. **The permit is released *after* the stats update.** Releasing first would let a caller observe
   `available() == 1` while `in_flight == 1`, an off-by-one that makes a monitoring dashboard look wrong during
   exactly the incident it is needed for.

## Complexity

| operation | time | space |
|---|---|---|
| `run`, uncontended | O(1) + the job | O(1) + the future |
| `run`, contended | O(1) park + wake per permit release | O(queued tasks) in the semaphore's wait list |
| stats | O(1) — five relaxed atomics | O(1) |
| whole batch of n jobs | wall clock ≈ `n / max_concurrent × job_time` | `max_concurrent` live futures |

The runner itself never queues jobs: the semaphore queues *tasks*, and the caller decides whether those are
`tokio::spawn`ed (unbounded tasks, bounded work) or collected into a `FuturesUnordered` (bounded both ways).

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `in_flight += 1` / `-= 1` by hand | an early `?` return leaks a slot: the runner deadlocks after N failures | `a_failed_job_still_releases_its_permit` |
| A permit taken outside the future | a cancelled task keeps its capacity forever | `a_panicking_job_releases_its_permit` |
| Spin-waiting for capacity | CPU burn, and the tasks that would free a slot can starve | the design: `acquire().await` |
| Unbounded spawning | "concurrency limit" that only limits the counter, not the connections | `the_limit_is_respected_and_every_job_runs` |
| `available_permits()` used as "jobs running" | it is the complement; adding them is `max_concurrent`, not `2 ×` | `max_concurrent()` implementation |
| No peak counter | the limit is a claim nobody can verify, in tests or in production | `peak_in_flight` assertions |
| `max_concurrent == 0` accepted | every job parks forever: a hang, not an error | `a_zero_limit_is_refused` |
| Releasing before recording the result | a dashboard sees `available` and `in_flight` disagree | the ordering note in `run` |

## Follow-ups

- **`try_run`** with `Semaphore::try_acquire`: reject instead of wait, which is what an HTTP handler needs when its
  queue is full (503 beats a 30 s hang).
- **Prioritised permits**: `Semaphore` has no priority; a weighted fair queue in front of it does, and that is item
  030's blocking queue with weights.
- **Graceful shutdown**: stop accepting, wait for in-flight permits, then exit — item 052 is exactly that problem, and
  `acquire_many` plus a closing flag is the shape.

## Drills

**S09 · Concurrency limits and backpressure; S10 · cancellation.** Exercise: replace `acquire().await` with a
`try_acquire` loop and `yield_now()` and re-run `the_limit_is_respected_and_every_job_runs` — it still passes, so
explain why the semaphore version is still better (it parks instead of spinning). Then add a cancellation token: a
cancelled job must release its permit *and* not be counted as completed.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. It builds on item 050's tokio
worker pool and item 037's counters; the semaphore-permit-as-guard shape is the standard `tokio` idiom. Written for
this item: the `RunnerStats` peak tracking, the release-after-stats ordering, the three permit-leak tests, and the
`stats_handle` for a caller that wants to publish them.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
