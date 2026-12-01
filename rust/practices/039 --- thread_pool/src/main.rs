//! A fixed-size thread pool: a channel of boxed jobs and a set of workers.
//!
//! Three things separate this from the textbook version, and all three are about
//! *failure* rather than happy paths:
//!
//! * a pool with zero workers would accept jobs it can never run, so `new` refuses
//!   it instead of hanging forever;
//! * a panicking job must not take its worker down with it, or the pool silently
//!   shrinks with every bug;
//! * `Drop` closes the channel and joins the workers, so "all queued jobs finished"
//!   is a property of the type instead of something the caller must remember.

use std::sync::{mpsc, Arc, Mutex};
use std::thread;

/// A boxed unit of work: `FnOnce` because it runs at most once, `Send` because it
/// crosses a thread boundary, `'static` because the worker outlives the caller's
/// stack frame.
type Job = Box<dyn FnOnce() + Send + 'static>;

/// A pool of `size` worker threads pulling jobs from one shared queue.
pub struct ThreadPool {
    workers: Vec<thread::JoinHandle<()>>,
    /// `Option` so `Drop` can close the channel (drop the sender) before joining:
    /// without that the workers block on `recv` forever and `join` hangs.
    sender: Option<mpsc::Sender<Job>>,
    size: usize,
}

impl ThreadPool {
    /// Creates a pool with `size` workers.
    ///
    /// # Panics
    ///
    /// Panics when `size == 0`. A pool with no workers accepts jobs and never runs
    /// them -- a hang that looks like a deadlock and reports nothing -- so failing
    /// at construction is the honest behaviour.
    pub fn new(size: usize) -> Self {
        assert!(size > 0, "a thread pool needs at least one worker");

        let (sender, receiver) = mpsc::channel::<Job>();
        // why: `Arc<Mutex<Receiver>>` is the classic single-consumer-channel
        // sharing trick -- `mpsc` has exactly one receiver, so the mutex serialises
        // the workers' `recv` calls. It also means only one worker sits in the
        // kernel waiting at a time, which is fine here and is what `crossbeam`'s
        // MPMC channel removes (see the README).
        let receiver = Arc::new(Mutex::new(receiver));

        let mut workers = Vec::with_capacity(size);
        for index in 0..size {
            let receiver = Arc::clone(&receiver);
            let worker = thread::Builder::new()
                // why: a name appears in panic messages and in `top`/`gdb`, which is
                // the difference between "a thread panicked" and "worker-2 panicked
                // while running a job".
                .name(format!("worker-{index}"))
                .spawn(move || {
                    loop {
                        // why: the guard is scoped to the *receive*, not to the
                        // job. Written as `while let Ok(job) = guard.recv()` the
                        // temporary guard lives until the end of the loop body, so
                        // the worker holds the queue mutex while it runs the job --
                        // and any job that waits for another job (a barrier, a
                        // future, a nested submit) deadlocks the pool. The
                        // concurrency test caught this; the extra block is the fix.
                        let received = {
                            let queue = receiver.lock().expect("job queue poisoned");
                            queue.recv()
                        };

                        let Ok(job) = received else { break };

                        // why: `catch_unwind` around each job. Without it a panicking
                        // job kills its worker, the pool shrinks by one, and `Drop`'s
                        // `join` turns the original panic into a second one during
                        // unwinding -- which aborts the process.
                        // `AssertUnwindSafe` is sound here because the job is consumed
                        // by the call and all shared state is behind the queue mutex,
                        // so no half-updated value is observable.
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                    }
                })
                .expect("spawn worker");

            workers.push(worker);
        }

        Self {
            workers,
            sender: Some(sender),
            size,
        }
    }

    /// Number of workers.
    pub fn size(&self) -> usize {
        self.size
    }

    /// Queues `job`; it runs as soon as a worker is free.
    ///
    /// # Panics
    ///
    /// Panics if the pool has been shut down -- calling `execute` on a dead pool is
    /// a bug, and silently dropping the job (what the `if let Some(sender)` version
    /// does) hides it.
    pub fn execute<F>(&self, job: F)
    where
        F: FnOnce() + Send + 'static,
    {
        self.sender
            .as_ref()
            .expect("thread pool has been shut down")
            .send(Box::new(job))
            .expect("worker threads are gone");
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        // Closing the channel is what ends the workers' `recv` loop; `join` then
        // waits for whatever each worker is currently running.
        drop(self.sender.take());

        for worker in self.workers.drain(..) {
            // why: `let _` rather than `.unwrap()`. A worker should not panic (jobs
            // are caught), but panicking *inside* `drop` while another panic is
            // unwinding aborts the process -- so the failure is swallowed instead.
            let _ = worker.join();
        }
    }
}

fn main() {
    let pool = ThreadPool::new(4);

    for index in 0..8 {
        pool.execute(move || {
            println!("job {index} ran on {:?}", std::thread::current().name());
        });
    }

    // Dropping the pool waits for every queued job, so nothing is lost here.
    drop(pool);
    println!("all jobs finished");
}

#[cfg(test)]
mod tests {
    use super::ThreadPool;
    use std::sync::{mpsc, Arc, Barrier, Mutex};
    use std::time::Duration;

    #[test]
    fn every_job_runs_and_drop_waits_for_them() {
        let counter = Arc::new(Mutex::new(0usize));
        {
            let pool = ThreadPool::new(4);
            for _ in 0..100 {
                let counter = Arc::clone(&counter);
                pool.execute(move || *counter.lock().unwrap() += 1);
            }
        } // drop: closes the channel and joins every worker

        assert_eq!(*counter.lock().unwrap(), 100);
    }

    #[test]
    #[should_panic(expected = "at least one worker")]
    fn a_pool_of_zero_workers_is_rejected() {
        // Accepting it would mean jobs are queued and never run: a hang with no
        // error message, which is worse than a panic at construction.
        let _pool = ThreadPool::new(0);
    }

    #[test]
    fn reports_its_size() {
        let pool = ThreadPool::new(3);
        assert_eq!(pool.size(), 3);
    }

    #[test]
    fn a_panicking_job_does_not_kill_the_worker() {
        // One worker, so ordering is deterministic: if the panic killed the worker,
        // the second job would never run and the timeout would fire.
        let pool = ThreadPool::new(1);
        let (tx, rx) = mpsc::channel();

        pool.execute(|| panic!("intentional, caught by the pool"));
        pool.execute(move || tx.send(7).expect("test receiver"));

        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)).expect("job 2 ran"),
            7
        );
    }

    #[test]
    fn jobs_run_concurrently_on_several_workers() {
        // Two jobs meet at a barrier, which can only happen if two workers are
        // running at the same time: a single-worker pool would deadlock and the
        // timeout would fail the test.
        let pool = ThreadPool::new(2);
        let barrier = Arc::new(Barrier::new(2));
        let (tx, rx) = mpsc::channel();

        for _ in 0..2 {
            let barrier = Arc::clone(&barrier);
            let tx = tx.clone();
            pool.execute(move || {
                barrier.wait();
                tx.send(()).expect("test receiver");
            });
        }

        rx.recv_timeout(Duration::from_secs(5)).expect("first pair");
        rx.recv_timeout(Duration::from_secs(5)).expect("second pair");
    }

    #[test]
    fn a_closed_channel_ends_the_workers() {
        // `drop` must return, not hang: this is the test that would fail if the
        // sender were never dropped (workers blocked in `recv` forever).
        let pool = ThreadPool::new(2);
        pool.execute(|| {});
        let start = std::time::Instant::now();
        drop(pool);
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
