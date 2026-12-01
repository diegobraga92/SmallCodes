# 032 · Producer-consumer with many consumers

One queue, `n` worker threads, and the two properties that make such a pipeline reviewable: **the output order is
the input order**, and **failures are values**. Everything else — the mutex, the `scope`, the clamping — follows
from those.

## Problem

- `map_many(jobs, workers, work)` applies `work` to every job on up to `workers` threads.
- Results come back in **input order**, regardless of which worker finished first.
- `map_many_fallible` returns `Vec<Result<R, E>>` in the same order, so a failed job does not abort the batch.
- `map_many_reporting` also returns the numbers: jobs submitted, workers actually spawned.
- `workers == 0` means serial; `workers > jobs.len()` is clamped to the job count.

## Interface

```rust
pub struct Stats { pub jobs: usize, pub workers: usize }
pub struct Report<R> { pub results: Vec<R>, pub stats: Stats }

pub fn map_many<T, R, F>(jobs: Vec<T>, workers: usize, work: F) -> Vec<R>
where T: Send, R: Send, F: Fn(T) -> R + Sync;

pub fn map_many_fallible<T, R, E, F>(jobs: Vec<T>, workers: usize, work: F) -> Vec<Result<R, E>>
where T: Send, R: Send, E: Send, F: Fn(T) -> Result<R, E> + Sync;

pub fn map_many_reporting<T, R, F>(jobs: Vec<T>, workers: usize, work: F) -> Report<R>;
```

Note what is *absent*: no `'static`, no `Arc<F>`, no `T: Clone`. The jobs are moved once and the closure is
borrowed by the workers.

## Why this design

1. **Index-carrying jobs, slot-written results.** The queue holds `(index, job)` pairs and each worker writes
   `slots[index] = Some(value)`. Output order is then a property of the data, not of the scheduler, so
   `the_output_does_not_depend_on_the_worker_count` can compare whole vectors across 1, 2, 3, 8 and 37 workers.
   A "parallel map" that returns completion order can only be checked for membership — and its callers all
   re-sort afterwards, which is a tax on every use to save nothing here.
2. **`thread::scope` instead of `'static + Arc`.** Scoped threads let workers borrow the closure and the caller's
   data, so `map_many(jobs, 4, |j| j + offset)` compiles with a stack-local `offset`. The alternative is
   `Arc::new(work)` cloned per worker, which exists only to satisfy a bound the scope removes;
   `workers_can_borrow_from_the_caller` is the compile-time proof.
3. **The queue lock is released before the work runs.** `let next = lock(&queue).pop_front();` takes the guard,
   pops, and drops it at the end of the statement. Holding it across `work(job)` would serialise every worker
   while still looking parallel — the classic "concurrency slower than serial" bug.
4. **A single `Mutex<VecDeque>` is a contention point, and that is stated.** Every pop is one lock; with 8
   workers on microsecond jobs the lock dominates. The real fix is a per-worker deque with work stealing, which
   needs `crossbeam` or a hand-written `AtomicUsize` cursor (item 048's territory), and it is not worth it for an
   item whose jobs are coarse.
5. **Failure is data.** `map_many_fallible` keeps a per-job `Result`, so a caller aggregates 4 failures out of
   10 and moves on. A panic inside a job is *not* converted to an error: `thread::scope` resumes it in the
   caller, which is the right loud failure for a bug (and the test asserts exactly that).
6. **Clamping is a decision, not a guard.** Zero workers would otherwise spawn nothing and return empty slots —
   the degenerate case is clamped to one, so the run is serial and correct. More workers than jobs is clamped to
   the job count, because 62 threads that immediately find an empty queue are pure overhead.
7. **Poison recovery.** A panicking job poisons both mutexes; every other worker would then hit `unwrap()` and
   panic too. Since a `pop_front` and a slot write cannot leave either structure half-updated, recovering the
   guard (`PoisonError::into_inner`) is sound and keeps one bad job from turning into a cascade.

## Complexity

| operation | time | space |
|---|---|---|
| queue pop | O(1) + one lock acquisition | O(jobs) in the queue |
| results write | O(1) + one lock acquisition | O(jobs) slots |
| whole run | O(jobs × work), wall clock ÷ workers while `work` dominates | O(jobs) |

Lock traffic is O(jobs): two acquisitions per job. If a job is cheaper than a mutex hand-off (~20 ns), the
pipeline is slower than the serial loop — which is the honest reason this design is for coarse jobs (parsing a
file, hashing a payload) rather than for `i * i`. The demo's 44 ms → 11 ms on four workers is the coarse case
working as intended.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Results appended on completion | output order changes with the schedule; every caller re-sorts | `results_keep_input_order` |
| Holding the queue lock across `work` | all workers serialise: no speedup, and it *looks* correct | the design: guard dropped inside the statement |
| `Arc<F>` + `'static` | callers cannot use local data without cloning or leaking | `workers_can_borrow_from_the_caller` |
| `workers == 0` accepted | nothing runs and every slot stays empty: a hang or a panic | `zero_workers_means_serial` |
| Spawning `workers` threads regardless of job count | 62 threads for 2 jobs, all measuring contention | `more_workers_than_jobs_is_clamped` |
| `unwrap()` on a poisoned mutex | one panicking job takes down every worker | the `lock()` helper |
| Panics turned into `Err` | a corrupted result is reported as a business failure | `a_panicking_job_takes_the_whole_run_down` |
| Jobs run more than once | duplicated side effects (double-charged card, twice-written row) | `every_job_runs_exactly_once` |

## Follow-ups

- **Work stealing**: one `VecDeque` per worker plus an `AtomicUsize` cursor over the shared input; compare
  against the single queue with a 10 µs job. That is the measurement that justifies the complexity.
- **A pipeline of stages** (parse → transform → write) with a bounded channel between them, which brings back
  item 030's `Condvar` queue and with it backpressure.
- **Cancellation**: a shared `AtomicBool` checked before each job, plus draining the queue — the piece that
  turns this into something a service can shut down (item 052 is the full version of that problem).

## Drills

**S04 · `Send` and `Sync`.** Exercise: remove `+ Sync` from `F` and read the compiler error — it explains that
`thread::scope` shares `&F` across threads, so `Sync` is exactly the bound required. Then put
`let next = lock(&queue).pop_front();` and `work(job)` in one statement and re-run the timing demo: the workers
serialise and the "4 worker" line stops being faster.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row, and the C++ counterpart of
this number is the classic `std::thread` + bounded-queue example, whose structure differs (no scoped threads, no
`Result`-in-place). Written for this item: the `(index, job)` queue with slot writes, the
`map_many`/`map_many_fallible`/`map_many_reporting` trio, the poison-recovering `lock` helper, and the nine
tests.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
