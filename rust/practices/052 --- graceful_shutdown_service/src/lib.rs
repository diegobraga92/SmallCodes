//! Graceful shutdown of a worker pool: stop accepting, decide what happens to the queue, and never lose a job.
//!
//! * **The one guarantee this item is about.** Every job a caller was *told* was accepted either runs to completion
//!   or is counted as dropped — nothing is silently lost, and nothing is counted twice. `submit` and `request_stop`
//!   both take the *same* mutex to read/modify `accepting`, so the decision "is this job in?" is a single atomic step
//!   with respect to shutdown. That is what makes `accepted == completed + dropped` hold under concurrent submitters,
//!   and it is asserted by a four-thread test rather than argued for in prose.
//! * **Two policies, because "graceful" is not one thing.** `Policy::Drain` finishes everything already queued;
//!   `Policy::Cancel` lets in-flight jobs finish and drops the queue, which is what a service with a hard deadline
//!   wants. The number dropped is reported, never guessed.
//! * **`ShutdownHandle` exists because a job may be the thing that decides to stop.** A job that calls
//!   `pool.shutdown(...)` would wait for its own worker to exit — a self-deadlock. The handle can only
//!   `request_stop` (non-blocking), so the deadlock is not representable; the owning thread keeps the blocking
//!   `shutdown`.
//! * **The blocking `shutdown` has a deadline, and reports `timed_out`.** A job stuck in a syscall must not hang the
//!   process forever, so the wait is bounded, and a timeout is a *reported outcome*, not a panic. If it times out the
//!   pool detaches its worker handles instead of joining threads that may never return.
//! * **No `unsafe`, no dependencies.** `Mutex` + two `Condvar`s (`work` to wake idle workers, `idle` to wake the
//!   supervisor) express the whole protocol with the standard library; the ordering rules are the mutex's job.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

type Job = Box<dyn FnOnce() + Send + 'static>;

/// What happens to jobs still queued when shutdown starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// Finish every job that was accepted.
    Drain,
    /// Finish the jobs already running, drop the rest.
    Cancel,
}

/// `submit` after shutdown has begun. The job was never accepted, so the caller knows it did not run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmitError {
    ShuttingDown,
}

/// What shutdown actually did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShutdownReport {
    pub accepted: usize,
    pub completed: usize,
    pub dropped: usize,
    /// Jobs that panicked (caught, so one bad job cannot wedge the pool).
    pub failed: usize,
    /// The workers were still busy when the deadline passed.
    pub timed_out: bool,
}

impl ShutdownReport {
    /// The invariant: an accepted job ran, panicked, or was reported dropped -- never none, never two of those.
    pub fn is_accounted_for(&self) -> bool {
        self.accepted == self.completed + self.dropped + self.failed
    }
}

/// A point-in-time view, for tests and metrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub accepted: usize,
    pub completed: usize,
    pub dropped: usize,
    pub failed: usize,
    pub queued: usize,
    pub in_flight: usize,
}

struct Inner {
    queue: VecDeque<Job>,
    /// Live worker threads; each decrements on exit.
    running: usize,
    in_flight: usize,
    accepting: bool,
    stopping: bool,
    accepted: usize,
    completed: usize,
    dropped: usize,
    failed: usize,
}

struct Shared {
    inner: Mutex<Inner>,
    /// Signalled when a job arrives or shutdown begins.
    work: Condvar,
    /// Signalled when a worker exits or completes, i.e. when the supervisor should re-check.
    idle: Condvar,
    policy: Policy,
}

impl Shared {
    /// Blocks until there is a job to run, or until the worker should exit. Retires the worker on `None`, under the
    /// lock, so `running` and the thread's lifetime agree.
    fn next_job(&self) -> Option<Job> {
        let mut inner = self.inner.lock().expect("pool mutex poisoned");
        loop {
            if let Some(job) = inner.queue.pop_front() {
                inner.in_flight += 1;
                return Some(job);
            }
            if inner.stopping {
                inner.running -= 1;
                self.idle.notify_all();
                return None;
            }
            inner = self.work.wait(inner).expect("pool mutex poisoned");
        }
    }

    fn finish_one(&self, panicked: bool) {
        let mut inner = self.inner.lock().expect("pool mutex poisoned");
        inner.in_flight -= 1;
        if panicked {
            inner.failed += 1;
        } else {
            inner.completed += 1;
        }
        self.idle.notify_all();
    }

    fn request_stop(&self) {
        let mut inner = self.inner.lock().expect("pool mutex poisoned");
        inner.accepting = false;
        // Idempotent: a second request must not count the same jobs as dropped twice, so the queue is emptied once.
        if !inner.stopping {
            inner.stopping = true;
            if self.policy == Policy::Cancel {
                inner.dropped += inner.queue.len();
                inner.queue.clear();
            }
        }
        drop(inner);
        self.work.notify_all();
    }

    fn snapshot(&self) -> Stats {
        let inner = self.inner.lock().expect("pool mutex poisoned");
        Stats {
            accepted: inner.accepted,
            completed: inner.completed,
            dropped: inner.dropped,
            failed: inner.failed,
            queued: inner.queue.len(),
            in_flight: inner.in_flight,
        }
    }
}

/// The pool. Dropping it without calling `shutdown` does a blocking `Drain`, so a forgotten shutdown leaks nothing.
pub struct WorkerPool {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
    /// Set when a shutdown timed out: joining threads that may never return would hang the process.
    detach_on_drop: bool,
}

/// A non-blocking stop request, cloneable and `Send`, safe to use from inside a job.
#[derive(Clone)]
pub struct ShutdownHandle {
    shared: Arc<Shared>,
}

impl ShutdownHandle {
    /// Asks the pool to stop. Never blocks, so calling it from a job cannot deadlock against that job's own worker.
    pub fn request_stop(&self) {
        self.shared.request_stop();
    }

    pub fn is_stopping(&self) -> bool {
        self.shared
            .inner
            .lock()
            .expect("pool mutex poisoned")
            .stopping
    }
}

impl WorkerPool {
    pub fn new(workers: usize, policy: Policy) -> Self {
        assert!(workers > 0, "a pool needs at least one worker");
        let shared = Arc::new(Shared {
            inner: Mutex::new(Inner {
                queue: VecDeque::new(),
                running: workers,
                in_flight: 0,
                accepting: true,
                stopping: false,
                accepted: 0,
                completed: 0,
                dropped: 0,
                failed: 0,
            }),
            work: Condvar::new(),
            idle: Condvar::new(),
            policy,
        });
        let handles = (0..workers)
            .map(|i| {
                let shared = Arc::clone(&shared);
                thread::Builder::new()
                    .name(format!("worker-{i}"))
                    .spawn(move || {
                        while let Some(job) = shared.next_job() {
                            // A panicking job must not wedge shutdown: the worker has to retire either way.
                            let panicked =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(job))
                                    .is_err();
                            shared.finish_one(panicked);
                        }
                    })
                    .expect("spawn worker")
            })
            .collect();
        Self {
            shared,
            workers: handles,
            detach_on_drop: false,
        }
    }

    /// Queues a job. `Err` means the pool had already begun shutting down and the job will never run.
    pub fn submit<F>(&self, job: F) -> Result<(), SubmitError>
    where
        F: FnOnce() + Send + 'static,
    {
        // The whole point: `accepting` is read under the same lock `request_stop` writes it under, so a submit and a
        // shutdown cannot both think they won.
        let mut inner = self.shared.inner.lock().expect("pool mutex poisoned");
        if !inner.accepting {
            return Err(SubmitError::ShuttingDown);
        }
        inner.queue.push_back(Box::new(job));
        inner.accepted += 1;
        drop(inner);
        self.shared.work.notify_one();
        Ok(())
    }

    /// Non-blocking stop request; see `ShutdownHandle` for the version a job may call.
    pub fn request_stop(&self) {
        self.shared.request_stop();
    }

    pub fn handle(&self) -> ShutdownHandle {
        ShutdownHandle {
            shared: Arc::clone(&self.shared),
        }
    }

    pub fn stats(&self) -> Stats {
        self.shared.snapshot()
    }

    /// Stops accepting, applies the policy, waits up to `timeout` for the workers, and reports what happened.
    pub fn shutdown(mut self, timeout: Duration) -> ShutdownReport {
        self.request_stop();
        let deadline = Instant::now() + timeout;
        let mut timed_out = false;
        let mut inner = self.shared.inner.lock().expect("pool mutex poisoned");
        while inner.running > 0 {
            let now = Instant::now();
            if now >= deadline {
                timed_out = true;
                break;
            }
            let (guard, _) = self
                .shared
                .idle
                .wait_timeout(inner, deadline - now)
                .expect("pool mutex poisoned");
            inner = guard;
        }
        let report = ShutdownReport {
            accepted: inner.accepted,
            completed: inner.completed,
            dropped: inner.dropped,
            failed: inner.failed,
            timed_out,
        };
        drop(inner);

        if timed_out {
            // Leaked, deliberately: a thread stuck in a job cannot be joined on our schedule.
            self.detach_on_drop = true;
        } else {
            for handle in self.workers.drain(..) {
                let _ = handle.join();
            }
        }
        report
    }
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        if self.detach_on_drop || self.workers.is_empty() {
            return;
        }
        // No shutdown call: drain and join, so a test that forgets cannot leave threads behind.
        self.request_stop();
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc;

    /// A reusable one-shot gate: a job blocks on `wait()` until the test calls `open()`. Lets a test hold a job
    /// in flight without sleeping, so "in-flight finishes, queued is dropped" is deterministic.
    #[derive(Clone, Default)]
    struct Gate {
        state: Arc<(Mutex<bool>, Condvar)>,
    }

    impl Gate {
        fn wait(&self) {
            let (lock, cv) = &*self.state;
            let mut open = lock.lock().unwrap();
            while !*open {
                open = cv.wait(open).unwrap();
            }
        }

        fn open(&self) {
            let (lock, cv) = &*self.state;
            *lock.lock().unwrap() = true;
            cv.notify_all();
        }
    }

    #[test]
    fn every_accepted_job_runs_once_under_drain() {
        let pool = WorkerPool::new(2, Policy::Drain);
        let ran = Arc::new(AtomicUsize::new(0));
        for _ in 0..20 {
            let ran = Arc::clone(&ran);
            pool.submit(move || {
                ran.fetch_add(1, Ordering::SeqCst);
            })
            .expect("accepted");
        }
        let report = pool.shutdown(Duration::from_secs(10));
        assert_eq!(report.accepted, 20);
        assert_eq!(report.completed, 20, "drain runs everything accepted");
        assert_eq!(report.dropped, 0);
        assert_eq!(ran.load(Ordering::SeqCst), 20, "and each exactly once");
        assert!(!report.timed_out);
        assert!(report.is_accounted_for());
    }

    #[test]
    fn submit_after_shutdown_begins_is_refused() {
        let pool = WorkerPool::new(1, Policy::Drain);
        pool.request_stop();
        assert_eq!(pool.submit(|| {}), Err(SubmitError::ShuttingDown));
        let report = pool.shutdown(Duration::from_secs(5));
        assert_eq!(
            report.accepted, 0,
            "a refused job is not counted as accepted"
        );
        assert!(report.is_accounted_for());
    }

    #[test]
    fn cancel_finishes_the_in_flight_job_and_drops_the_queue() {
        let pool = WorkerPool::new(1, Policy::Cancel);
        let gate = Gate::default();
        let started = Arc::new(AtomicBool::new(false));

        let (gate_job, started_job) = (gate.clone(), Arc::clone(&started));
        pool.submit(move || {
            started_job.store(true, Ordering::SeqCst);
            gate_job.wait();
        })
        .expect("accepted");
        // The blocked job occupies the only worker; the rest are guaranteed to still be queued.
        while !started.load(Ordering::SeqCst) {
            thread::yield_now();
        }
        for _ in 0..3 {
            pool.submit(|| {}).expect("accepted before stop");
        }
        assert_eq!(pool.stats().queued, 3);

        let report = {
            pool.request_stop();
            gate.open();
            pool.shutdown(Duration::from_secs(5))
        };
        assert_eq!(report.accepted, 4);
        assert_eq!(report.completed, 1, "the in-flight job finished");
        assert_eq!(report.dropped, 3, "the queue was dropped, and counted");
        assert!(report.is_accounted_for());
    }

    #[test]
    fn a_panicking_job_is_counted_as_failed_and_the_worker_survives() {
        let pool = WorkerPool::new(1, Policy::Drain);
        let after = Arc::new(AtomicBool::new(false));
        pool.submit(|| panic!("a job that panics"))
            .expect("accepted");
        let flag = Arc::clone(&after);
        pool.submit(move || flag.store(true, Ordering::SeqCst))
            .expect("accepted");
        let report = pool.shutdown(Duration::from_secs(5));
        assert_eq!(report.failed, 1, "the panic is an outcome, not a lost job");
        assert_eq!(report.completed, 1, "the next job still ran on that worker");
        assert!(!report.timed_out, "a panicking job must not wedge shutdown");
        assert!(after.load(Ordering::SeqCst));
        assert!(report.is_accounted_for());
    }

    #[test]
    fn a_job_may_request_stop_without_deadlocking_itself() {
        let pool = WorkerPool::new(1, Policy::Drain);
        let handle = pool.handle();
        assert!(!handle.is_stopping());
        pool.submit(move || handle.request_stop())
            .expect("accepted");
        // The job returns, the worker sees `stopping` with an empty queue, retires, and the supervisor wakes up.
        let report = pool.shutdown(Duration::from_secs(5));
        assert!(
            !report.timed_out,
            "request_stop from a job must not deadlock"
        );
        assert_eq!(report.completed, 1);
    }

    #[test]
    fn a_stuck_job_times_out_instead_of_hanging_the_process() {
        let pool = WorkerPool::new(1, Policy::Drain);
        let gate = Gate::default();
        let (g, (tx, rx)) = (gate.clone(), mpsc::channel::<()>());
        pool.submit(move || {
            g.wait();
            let _ = tx.send(());
        })
        .expect("accepted");
        let report = pool.shutdown(Duration::from_millis(50));
        assert!(
            report.timed_out,
            "the job never returns, so shutdown gives up"
        );
        assert_eq!(report.accepted, 1);
        assert_eq!(report.completed, 0);
        // Let the orphaned worker finish so the test leaves nothing blocked behind.
        gate.open();
        rx.recv_timeout(Duration::from_secs(5))
            .expect("job released");
    }

    #[test]
    fn a_double_stop_request_does_not_drop_jobs_twice() {
        let pool = WorkerPool::new(1, Policy::Cancel);
        let gate = Gate::default();
        let (g, started) = (gate.clone(), Arc::new(AtomicBool::new(false)));
        let s = Arc::clone(&started);
        pool.submit(move || {
            s.store(true, Ordering::SeqCst);
            g.wait();
        })
        .expect("accepted");
        while !started.load(Ordering::SeqCst) {
            thread::yield_now();
        }
        pool.submit(|| {}).expect("accepted");
        pool.submit(|| {}).expect("accepted");

        pool.request_stop();
        pool.request_stop();
        assert_eq!(pool.stats().dropped, 2, "counted once, not twice");
        gate.open();
        let report = pool.shutdown(Duration::from_secs(5));
        assert_eq!(report.dropped, 2);
        assert!(report.is_accounted_for());
    }

    /// The invariant under contention: four threads submit while the owner stops the pool. Whatever the interleaving,
    /// a job is never both accepted and lost, and never run without having been accepted.
    #[test]
    fn every_accepted_job_is_accounted_for_while_shutdown_races_submitters() {
        let pool = Arc::new(WorkerPool::new(3, Policy::Cancel));
        let ran = Arc::new(AtomicUsize::new(0));
        let start = Arc::new(std::sync::Barrier::new(5));

        let submitters: Vec<_> = (0..4)
            .map(|_| {
                let pool = Arc::clone(&pool);
                let ran = Arc::clone(&ran);
                let start = Arc::clone(&start);
                thread::spawn(move || {
                    start.wait();
                    let mut accepted = 0;
                    for _ in 0..250 {
                        let ran = Arc::clone(&ran);
                        if pool
                            .submit(move || {
                                ran.fetch_add(1, Ordering::SeqCst);
                            })
                            .is_ok()
                        {
                            accepted += 1;
                        }
                    }
                    accepted
                })
            })
            .collect();

        start.wait();
        pool.request_stop();
        let accepted_by_callers: usize = submitters.into_iter().map(|t| t.join().unwrap()).sum();

        // `Arc<WorkerPool>` cannot be consumed, so drive the wait directly: request_stop idempotent, then join.
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let stats = pool.stats();
            if stats.in_flight == 0 && stats.queued == 0 {
                break;
            }
            assert!(Instant::now() < deadline, "pool did not settle: {stats:?}");
            thread::sleep(Duration::from_millis(1));
        }
        pool.request_stop();
        let stats = pool.stats();
        assert_eq!(
            stats.accepted, accepted_by_callers,
            "the pool's count and the callers' agreed count must match"
        );
        assert_eq!(
            stats.accepted,
            stats.completed + stats.dropped + stats.failed,
            "accepted == run + dropped + failed, got {stats:?}"
        );
        assert_eq!(
            ran.load(Ordering::SeqCst),
            stats.completed,
            "every completed job actually executed"
        );
    }

    #[test]
    fn drain_never_drops_an_accepted_job_even_at_the_stop_line() {
        let pool = WorkerPool::new(1, Policy::Drain);
        let gate = Gate::default();
        let (gate_job, seen) = (gate.clone(), Arc::new(AtomicUsize::new(0)));
        let (g, s) = (gate_job.clone(), Arc::clone(&seen));
        pool.submit(move || {
            g.wait();
            s.fetch_add(1, Ordering::SeqCst);
        })
        .expect("accepted");
        for _ in 0..5 {
            let s = Arc::clone(&seen);
            pool.submit(move || {
                s.fetch_add(1, Ordering::SeqCst);
            })
            .expect("accepted");
        }
        gate.open();
        let report = pool.shutdown(Duration::from_secs(10));
        assert_eq!(report.completed, 6);
        assert_eq!(report.dropped, 0);
        assert_eq!(seen.load(Ordering::SeqCst), 6);
    }
}
