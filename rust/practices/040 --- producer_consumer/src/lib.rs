//! Many consumers, one queue: `map_many` fans a batch of jobs out to `n` worker threads.
//!
//! * **Ordered results, whatever the schedule.** Each job carries its index into the input, and results are
//!   written to `out[index]`. The output is therefore the same vector for one worker or for sixty-four, which
//!   is what makes this testable: a "parallel map" whose output order depends on completion order cannot be
//!   asserted against a single expected vector, only checked for membership.
//! * **`thread::scope`, not `'static` plus `Arc`.** Scoped threads let a worker borrow from the caller's
//!   frame, so `map_many(jobs, 4, |job| job + offset)` compiles with a local `offset` and no `Arc` traffic.
//!   The usual `Arc<F>` + `'static` version is a page of ceremony to work around a bound the scope removes.
//! * **One `Mutex<VecDeque>` for the queue is a contention point, and the docs say so.** Every pop takes the
//!   same lock, so throughput plateaus as workers grow; the fix is a per-worker deque with work stealing, which
//!   is a different item. For "many consumers over a few hundred jobs" the single queue is the right amount of
//!   machinery, and pretending otherwise is how a `crossbeam` dependency appears in a 40-minute exercise.
//! * **Failure is a value, not a panic.** `map_many_fallible` returns `Vec<Result<R, E>>` in input order, so a
//!   failed job is data the caller can aggregate. A panic inside a job still propagates — `thread::scope`
//!   resumes it at the end of the scope — but that is reserved for bugs, not for "job 41 timed out".
//! * **`workers == 0` means serial, and `workers > jobs.len()` is clamped.** Both avoid a worker that
//!   immediately finds an empty queue and exits while the caller expects parallelism; both are asserted, so the
//!   degenerate configurations are decisions rather than accidents.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

/// What a run actually did, as opposed to what it was asked to do.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub jobs: usize,
    /// Workers spawned after clamping `workers` to `1..=jobs`.
    pub workers: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report<R> {
    pub results: Vec<R>,
    pub stats: Stats,
}

/// Lock helper: a panicking job poisons the queue and the result slots, and every other worker would then
/// fail on `unwrap()`. Neither structure can be left half-updated by a panic (a `pop_front` either happened or
/// it did not), so recovering the guard is safe and keeps one bad job from wedging the rest.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Applies `work` to every job on `workers` threads; results keep input order.
pub fn map_many<T, R, F>(jobs: Vec<T>, workers: usize, work: F) -> Vec<R>
where
    T: Send,
    R: Send,
    F: Fn(T) -> R + Sync,
{
    map_many_reporting(jobs, workers, work).results
}

/// Fallible variant: a failing job yields `Err` in its own slot instead of aborting the batch.
pub fn map_many_fallible<T, R, E, F>(jobs: Vec<T>, workers: usize, work: F) -> Vec<Result<R, E>>
where
    T: Send,
    R: Send,
    E: Send,
    F: Fn(T) -> Result<R, E> + Sync,
{
    map_many(jobs, workers, work)
}

/// `map_many` plus the numbers describing what happened.
pub fn map_many_reporting<T, R, F>(jobs: Vec<T>, workers: usize, work: F) -> Report<R>
where
    T: Send,
    R: Send,
    F: Fn(T) -> R + Sync,
{
    let total = jobs.len();
    if total == 0 {
        return Report {
            results: Vec::new(),
            stats: Stats {
                jobs: 0,
                workers: 0,
            },
        };
    }
    // why: one worker is the floor (a run with zero workers would do nothing at all), and one worker per job
    // is the ceiling (extra threads would find an empty queue and exit immediately).
    let workers = workers.clamp(1, total);

    let queue = Mutex::new(jobs.into_iter().enumerate().collect::<VecDeque<_>>());
    let slots = Mutex::new((0..total).map(|_| None).collect::<Vec<Option<R>>>());

    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    // why: the guard is dropped before `work` runs. Holding the queue lock across arbitrary
                    // user code serialises every worker, which is the classic "parallel" pipeline that runs
                    // slower than the serial one.
                    let next = lock(&queue).pop_front();
                    let Some((index, job)) = next else {
                        break; // the queue is empty: this worker is done, not blocked
                    };
                    let value = work(job);
                    lock(&slots)[index] = Some(value);
                }
            });
        }
    });

    let results = slots
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner)
        .into_iter()
        .map(|slot| slot.expect("every job is written exactly once"))
        .collect();

    Report {
        results,
        stats: Stats {
            jobs: total,
            workers,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn results_keep_input_order() {
        let jobs: Vec<u32> = (0..64).collect();
        let results = map_many(jobs, 4, |job| format!("job-{job:02}"));
        let expected: Vec<String> = (0..64).map(|job| format!("job-{job:02}")).collect();
        assert_eq!(
            results, expected,
            "completion order must not leak into the output"
        );
    }

    #[test]
    fn the_output_does_not_depend_on_the_worker_count() {
        let jobs: Vec<u64> = (0..200).collect();
        let serial = map_many(jobs.clone(), 1, |job| job * job % 97);
        for workers in [2, 3, 8, 37] {
            assert_eq!(
                map_many(jobs.clone(), workers, |job| job * job % 97),
                serial
            );
        }
    }

    #[test]
    fn every_job_runs_exactly_once() {
        let runs = AtomicUsize::new(0);
        let jobs: Vec<usize> = (0..1000).collect();
        let results = map_many(jobs, 8, |job| {
            runs.fetch_add(1, Ordering::Relaxed);
            job
        });
        assert_eq!(runs.load(Ordering::Relaxed), 1000);
        assert_eq!(results.len(), 1000);
        assert_eq!(results[0], 0);
        assert_eq!(results[999], 999);
    }

    #[test]
    fn an_empty_batch_spawns_nothing() {
        let report = map_many_reporting(Vec::<u8>::new(), 8, |job| job);
        assert!(report.results.is_empty());
        assert_eq!(
            report.stats,
            Stats {
                jobs: 0,
                workers: 0
            }
        );
    }

    #[test]
    fn zero_workers_means_serial() {
        let report = map_many_reporting(vec![1, 2, 3], 0, |job| job * 2);
        assert_eq!(report.results, [2, 4, 6]);
        assert_eq!(
            report.stats,
            Stats {
                jobs: 3,
                workers: 1
            },
            "the floor is one worker, not zero"
        );
    }

    #[test]
    fn more_workers_than_jobs_is_clamped() {
        let report = map_many_reporting(vec![7, 8], 64, |job| job);
        assert_eq!(report.results, [7, 8]);
        assert_eq!(
            report.stats,
            Stats {
                jobs: 2,
                workers: 2
            },
            "spawning 62 threads that find an empty queue is waste, not parallelism"
        );
    }

    #[test]
    fn workers_can_borrow_from_the_caller() {
        // `thread::scope` is the reason this compiles: no `'static`, no `Arc`, no clone of the data.
        let offset = 100;
        let table = [10, 20, 30];
        let results = map_many(vec![0usize, 1, 2], 3, |index| table[index] + offset);
        assert_eq!(results, [110, 120, 130]);
    }

    #[test]
    fn fallible_jobs_fail_in_place() {
        let jobs: Vec<i32> = (0..10).collect();
        let results = map_many_fallible(jobs, 4, |job| {
            if job % 3 == 0 {
                Err(format!("divisible by three: {job}"))
            } else {
                Ok(job * 2)
            }
        });
        assert_eq!(results.len(), 10);
        assert_eq!(results[1], Ok(2));
        assert_eq!(results[3], Err(String::from("divisible by three: 3")));
        assert_eq!(results[9], Err(String::from("divisible by three: 9")));
        assert_eq!(results.iter().filter(|result| result.is_err()).count(), 4);
    }

    #[test]
    fn a_panicking_job_takes_the_whole_run_down() {
        // why: a panic in a scoped thread is resumed at the end of the scope. That is deliberate -- a panicking
        // job is a bug in the job, not a data condition, and swallowing it would hide a corrupted result.
        let outcome = std::panic::catch_unwind(|| {
            map_many(vec![1, 2, 3], 2, |job| {
                assert!(job != 2, "job 2 exploded");
                job
            })
        });
        assert!(outcome.is_err(), "the panic propagated to the caller");
    }
}
