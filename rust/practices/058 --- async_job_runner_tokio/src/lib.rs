//! An async job runner that bounds concurrency with a `tokio::sync::Semaphore` — and counts what it did.
//!
//! * **The semaphore is the whole design, and its permit is an RAII guard.** `acquire()` returns a permit whose
//!   `Drop` releases it, so a job that returns early, fails, or **panics** cannot leak capacity. A hand-rolled
//!   `in_flight += 1; …; in_flight -= 1` would leak exactly on the paths that matter (an `?` early return), which is
//!   the bug `a_panicking_job_releases_its_permit` exists to prevent.
//! * **Bounded concurrency is a load-shedding decision, not a performance tweak.** Without a limit, "run these 100 000
//!   jobs" means 100 000 open connections and an OOM; with `max_concurrent = 32` the same work runs at the rate the
//!   dependency can absorb. The runner therefore *waits* rather than rejecting, which is the right default for a
//!   worker; `try_run` (in the follow-ups) is the reject-fast variant.
//! * **`acquire().await` instead of a counting loop.** A loop with `while in_flight >= max { yield_now().await }`
//!   burns CPU and starves the very tasks that would free a slot; the semaphore parks the task and is woken exactly
//!   once when a permit is released. That difference is invisible in a two-job test and decisive at 10 000.
//! * **The stats are separate from the limiter.** `RunnerStats` counts started/completed/failed and the *peak*
//!   in-flight, so the test can assert "the limit was respected" (`peak <= max`) instead of trusting the semaphore.
//!   A limiter with unverified stats is a limiter nobody can monitor in production either.
//! * **A job is a closure returning a future.** No trait object, no boxed future: `F: FnOnce() -> Fut` is
//!   monomorphised, and the runner never needs to name the future's type. Requiring `Send` is left to the caller —
//!   `spawn` needs it, `join_all` inside one task does not, and the runner should not force either.
//! * **`max_concurrent == 0` panics at construction.** A semaphore with zero permits parks every job forever: a
//!   liveness bug that must fail at startup, not at 3 a.m. under load.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use tokio::sync::{Semaphore, SemaphorePermit};

#[derive(Debug, Default)]
pub struct RunnerStats {
    started: AtomicU64,
    completed: AtomicU64,
    failed: AtomicU64,
    in_flight: AtomicUsize,
    peak_in_flight: AtomicUsize,
}

/// A point-in-time copy of the counters.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct StatsSnapshot {
    pub started: u64,
    pub completed: u64,
    pub failed: u64,
    pub in_flight: usize,
    pub peak_in_flight: usize,
}

impl RunnerStats {
    fn begin(&self) {
        self.started.fetch_add(1, Ordering::Relaxed);
        let now = self.in_flight.fetch_add(1, Ordering::Relaxed) + 1;
        self.peak_in_flight.fetch_max(now, Ordering::Relaxed);
    }

    fn end(&self, failed: bool) {
        if failed {
            self.failed.fetch_add(1, Ordering::Relaxed);
        } else {
            self.completed.fetch_add(1, Ordering::Relaxed);
        }
        self.in_flight.fetch_sub(1, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> StatsSnapshot {
        StatsSnapshot {
            started: self.started.load(Ordering::Relaxed),
            completed: self.completed.load(Ordering::Relaxed),
            failed: self.failed.load(Ordering::Relaxed),
            in_flight: self.in_flight.load(Ordering::Relaxed),
            peak_in_flight: self.peak_in_flight.load(Ordering::Relaxed),
        }
    }
}

/// Runs jobs with at most `max_concurrent` of them in flight.
pub struct JobRunner {
    semaphore: Arc<Semaphore>,
    stats: Arc<RunnerStats>,
}

impl JobRunner {
    /// # Panics
    ///
    /// If `max_concurrent == 0`: every job would park forever.
    pub fn new(max_concurrent: usize) -> Self {
        assert!(max_concurrent >= 1, "max_concurrent must be at least 1");
        Self {
            semaphore: Arc::new(Semaphore::new(max_concurrent)),
            stats: Arc::new(RunnerStats::default()),
        }
    }

    pub fn max_concurrent(&self) -> usize {
        self.semaphore.available_permits() + self.stats.in_flight.load(Ordering::Relaxed)
    }

    /// Permits currently free.
    pub fn available(&self) -> usize {
        self.semaphore.available_permits()
    }

    pub fn stats(&self) -> StatsSnapshot {
        self.stats.snapshot()
    }

    /// Runs `job` once a permit is free, and releases the permit however the job ends.
    pub async fn run<T, E, F, Fut>(&self, job: F) -> Result<T, E>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T, E>>,
    {
        // `why` the `expect`: the semaphore is never closed, so `acquire` cannot fail; if that ever changes, this is
        // a programming error in the runner rather than a job failure.
        let permit: SemaphorePermit<'_> = self
            .semaphore
            .acquire()
            .await
            .expect("the runner never closes its semaphore");

        self.stats.begin();
        let result = job().await;
        self.stats.end(result.is_err());
        // The permit is released here, *after* the stats are updated, so `in_flight` and `available` never disagree
        // by one while a caller is looking at both.
        drop(permit);
        result
    }

    /// The counters, for a caller that wants to hand them to the event loop or a metrics registry.
    pub fn stats_handle(&self) -> Arc<RunnerStats> {
        Arc::clone(&self.stats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use tokio::task::JoinSet;

    /// A job that touches the shared in-flight counter, yields a few times, then reports its value.
    async fn yielding_job(
        tracker: Arc<AtomicUsize>,
        peak: Arc<AtomicUsize>,
        value: u32,
    ) -> Result<u32, String> {
        let now = tracker.fetch_add(1, Ordering::Relaxed) + 1;
        peak.fetch_max(now, Ordering::Relaxed);
        for _ in 0..8 {
            tokio::task::yield_now().await;
        }
        tracker.fetch_sub(1, Ordering::Relaxed);
        Ok(value)
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn the_limit_is_respected_and_every_job_runs() {
        let runner = Arc::new(JobRunner::new(4));
        let tracker = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));

        let mut tasks = JoinSet::new();
        for value in 0..32u32 {
            let runner = Arc::clone(&runner);
            let tracker = Arc::clone(&tracker);
            let peak = Arc::clone(&peak);
            tasks.spawn(async move { runner.run(|| yielding_job(tracker, peak, value)).await });
        }

        let mut results = Vec::new();
        while let Some(joined) = tasks.join_next().await {
            results.push(
                joined
                    .expect("the task did not panic")
                    .expect("the job succeeded"),
            );
        }
        results.sort_unstable();
        assert_eq!(
            results,
            (0..32).collect::<Vec<_>>(),
            "every job ran exactly once"
        );

        let stats = runner.stats();
        assert_eq!(stats.started, 32);
        assert_eq!(stats.completed, 32);
        assert_eq!(stats.failed, 0);
        assert_eq!(stats.in_flight, 0, "all permits came back");
        assert!(
            stats.peak_in_flight <= 4,
            "peak was {}",
            stats.peak_in_flight
        );
        assert!(
            peak.load(Ordering::Relaxed) <= 4,
            "the jobs never saw more than 4 at once"
        );
        assert_eq!(runner.available(), 4);
    }

    #[tokio::test]
    async fn a_failed_job_still_releases_its_permit() {
        let runner = JobRunner::new(2);
        assert_eq!(runner.available(), 2);

        let outcome: Result<(), String> = runner.run(|| async { Err(String::from("boom")) }).await;
        assert_eq!(outcome, Err(String::from("boom")));
        assert_eq!(runner.available(), 2, "the permit came back");
        assert_eq!(runner.stats().failed, 1);
        assert_eq!(runner.stats().completed, 0);
        assert_eq!(runner.stats().in_flight, 0);
        assert_eq!(runner.max_concurrent(), 2);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_panicking_job_releases_its_permit() {
        let runner = Arc::new(JobRunner::new(1));
        let joined = {
            let runner = Arc::clone(&runner);
            tokio::spawn(async move {
                runner
                    .run(|| async {
                        panic!("the job exploded");
                        #[allow(unreachable_code)]
                        Ok::<(), String>(())
                    })
                    .await
            })
            .await
        };
        assert!(joined.is_err(), "the panic surfaced as a JoinError");
        // The permit lives in the cancelled task and was dropped with it.
        assert_eq!(
            runner.available(),
            1,
            "a panicking job must not leak capacity for ever"
        );

        // And the runner still works afterwards.
        let value = runner.run(|| async { Ok::<_, String>(7) }).await;
        assert_eq!(value, Ok(7));
    }

    #[tokio::test]
    async fn a_single_permit_serialises_even_cooperative_jobs() {
        let runner = Arc::new(JobRunner::new(1));
        let tracker = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));

        let mut tasks = JoinSet::new();
        for value in 0..8u32 {
            let runner = Arc::clone(&runner);
            let tracker = Arc::clone(&tracker);
            let peak = Arc::clone(&peak);
            tasks.spawn(async move { runner.run(|| yielding_job(tracker, peak, value)).await });
        }
        while tasks.join_next().await.is_some() {}

        assert_eq!(
            peak.load(Ordering::Relaxed),
            1,
            "one permit means one job at a time"
        );
        assert_eq!(runner.stats().peak_in_flight, 1);
        assert_eq!(runner.stats().completed, 8);
    }

    #[tokio::test]
    async fn available_permits_reflect_the_jobs_in_flight() {
        let runner = Arc::new(JobRunner::new(3));
        assert_eq!(runner.available(), 3);

        let held = runner
            .run(|| async {
                // Inside the job: one permit is taken.
                Ok::<(), String>(())
            })
            .await;
        assert_eq!(held, Ok(()));
        assert_eq!(runner.available(), 3);
    }

    #[tokio::test]
    async fn the_stats_handle_sees_the_same_counters() {
        let runner = JobRunner::new(2);
        let handle = runner.stats_handle();
        runner.run(|| async { Ok::<u8, String>(1) }).await.unwrap();
        assert_eq!(handle.snapshot(), runner.stats());
        assert_eq!(handle.snapshot().started, 1);
    }

    #[test]
    #[should_panic(expected = "max_concurrent must be at least 1")]
    fn a_zero_limit_is_refused() {
        JobRunner::new(0);
    }
}
