//! A worker pool that drains a queue of inputs into a sink of outputs.
//!
//! The pieces are deliberately boring, and each one answers a failure the other
//! pieces cannot:
//!
//! * N threads pull from one [`BoundedQueue`], so a slow job never blocks the
//!   reader and a slow reader never starves a worker.
//! * The sink is behind a `Mutex` because workers must not interleave their
//!   writes; for a `BufWriter` that is also a correctness requirement.
//! * A panicking handler is **caught**: one poisoned record must not take the
//!   pool down, so the panic is counted and the worker keeps going. The mutex
//!   may end up poisoned anyway, which is why every lock in this crate uses
//!   `PoisonError::into_inner`.
//! * A sink error **is** fatal: the first one is stored, the abort flag is set
//!   and the input queue is closed. Closing it is what releases a producer
//!   blocked on a full queue, which is the only deadlock this design can have.
//!
//! The pool never reports an error through the worker threads themselves. It
//! parks the first `io::Error` in a slot and returns it from
//! [`WorkerPool::shutdown`], so the caller gets one clear failure instead of a
//! race between threads.

use std::fmt;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use crate::queue::BoundedQueue;
use crate::sink::Sink;
use crate::stats::Stats;

/// The work a pool knows how to do.
///
/// `handle` takes `&self`, so the handler is shared by reference across workers
/// and must be `Sync`. Anything that needs mutable state puts an atomic or a
/// mutex inside it, which is the honest way to say "shared counter".
pub trait Handler: Send + Sync + 'static {
    type Input: Send + 'static;
    type Output: Send + 'static;

    fn handle(&self, input: Self::Input) -> Self::Output;
}

/// The input queue was closed before the item could be submitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmitError {
    Closed,
}

impl fmt::Display for SubmitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the worker queue is closed")
    }
}

impl std::error::Error for SubmitError {}

/// Why a pool could not be built.
#[derive(Debug)]
pub enum PoolError {
    NoWorkers,
    NoQueueCapacity,
    Spawn(io::Error),
}

impl fmt::Display for PoolError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PoolError::NoWorkers => formatter.write_str("a worker pool needs at least one worker"),
            PoolError::NoQueueCapacity => {
                formatter.write_str("a worker pool needs a non-zero queue capacity")
            }
            PoolError::Spawn(error) => write!(formatter, "could not start a worker: {error}"),
        }
    }
}

impl std::error::Error for PoolError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            PoolError::Spawn(error) => Some(error),
            PoolError::NoWorkers | PoolError::NoQueueCapacity => None,
        }
    }
}

/// `size` threads sharing one input queue and one sink.
pub struct WorkerPool<H: Handler, S: Sink<Item = H::Output> + Send + 'static> {
    queue: Arc<BoundedQueue<H::Input>>,
    sink: Arc<Mutex<S>>,
    stats: Arc<Stats>,
    errors: Arc<Mutex<Option<io::Error>>>,
    workers: Vec<JoinHandle<()>>,
    size: usize,
}

impl<H: Handler, S: Sink<Item = H::Output> + Send + 'static> WorkerPool<H, S> {
    /// Starts the threads immediately; there is no "start" step to forget.
    pub fn new(
        size: usize,
        queue_capacity: usize,
        handler: H,
        sink: S,
        stats: Arc<Stats>,
    ) -> Result<Self, PoolError> {
        if size == 0 {
            return Err(PoolError::NoWorkers);
        }
        if queue_capacity == 0 {
            return Err(PoolError::NoQueueCapacity);
        }

        let queue = Arc::new(BoundedQueue::new(queue_capacity));
        let sink = Arc::new(Mutex::new(sink));
        let errors = Arc::new(Mutex::new(None));
        let handler = Arc::new(handler);

        let mut workers = Vec::with_capacity(size);
        for index in 0..size {
            let worker_queue = Arc::clone(&queue);
            let worker_sink = Arc::clone(&sink);
            let worker_stats = Arc::clone(&stats);
            let worker_errors = Arc::clone(&errors);
            let worker_handler = Arc::clone(&handler);

            let spawned = thread::Builder::new()
                .name(format!("worker-{index}"))
                .spawn(move || {
                    run_worker(
                        worker_handler,
                        worker_queue,
                        worker_sink,
                        worker_stats,
                        worker_errors,
                    );
                });

            match spawned {
                Ok(worker) => workers.push(worker),
                Err(error) => {
                    // Half a pool is worse than none: release the threads that
                    // did start before reporting the failure.
                    queue.close();
                    for started in workers.drain(..) {
                        let _ = started.join();
                    }
                    return Err(PoolError::Spawn(error));
                }
            }
        }

        Ok(Self {
            queue,
            sink,
            stats,
            errors,
            workers,
            size,
        })
    }

    pub fn size(&self) -> usize {
        self.size
    }

    /// How many inputs are waiting right now.
    pub fn queued(&self) -> usize {
        self.queue.len()
    }

    pub fn stats(&self) -> &Arc<Stats> {
        &self.stats
    }

    /// Blocks while the queue is full. This is the backpressure path.
    pub fn submit(&self, input: H::Input) -> Result<(), SubmitError> {
        self.queue.push(input).map_err(|_| SubmitError::Closed)
    }

    /// Stops the workers, flushes the sink and reports the first fatal error.
    ///
    /// Idempotent: the second call finds no workers and returns the flush
    /// result, so `Drop` can call it without special-casing.
    pub fn shutdown(&mut self) -> io::Result<()> {
        self.queue.close();
        for worker in self.workers.drain(..) {
            // A worker can only unwind through `catch_unwind`, so a join error
            // means something outside the handler panicked; the error slot and
            // the counters are the real report either way.
            let _ = worker.join();
        }
        let flush_result = self
            .sink
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .flush();
        match self.take_error() {
            Some(error) => Err(error),
            None => flush_result,
        }
    }

    fn take_error(&self) -> Option<io::Error> {
        self.errors
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

impl<H: Handler, S: Sink<Item = H::Output> + Send + 'static> Drop for WorkerPool<H, S> {
    fn drop(&mut self) {
        // Dropping a pool must not leak threads or lose buffered output.
        let _ = self.shutdown();
    }
}

/// Keeps the first error and ignores the rest: the first one is the cause.
fn store_error(slot: &Mutex<Option<io::Error>>, error: io::Error) {
    let mut guard = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if guard.is_none() {
        *guard = Some(error);
    }
}

/// One worker's life: pop, handle, accept, repeat until the queue closes.
fn run_worker<H, S>(
    handler: Arc<H>,
    queue: Arc<BoundedQueue<H::Input>>,
    sink: Arc<Mutex<S>>,
    stats: Arc<Stats>,
    errors: Arc<Mutex<Option<io::Error>>>,
) where
    H: Handler,
    S: Sink<Item = H::Output>,
{
    while let Some(input) = queue.pop() {
        // The handler is user code; a panic in it is a data problem, not a
        // reason to lose the other 99% of the file.
        let handled = panic::catch_unwind(AssertUnwindSafe(|| handler.handle(input)));
        let output = match handled {
            Ok(output) => output,
            Err(_) => {
                stats.handler_panicked();
                continue;
            }
        };

        let accepted = {
            let mut guard = sink.lock().unwrap_or_else(PoisonError::into_inner);
            guard.accept(output)
        };

        if let Err(error) = accepted {
            store_error(&errors, error);
            stats.request_abort();
            // Closing the input queue is what releases a producer blocked on a
            // full queue; without it this error would deadlock the pipeline.
            queue.close();
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Double;

    impl Handler for Double {
        type Input = u64;
        type Output = u64;

        fn handle(&self, input: u64) -> u64 {
            input * 2
        }
    }

    struct Flaky;

    impl Handler for Flaky {
        type Input = u64;
        type Output = u64;

        fn handle(&self, input: u64) -> u64 {
            assert_ne!(input, 7, "the handler refuses seven");
            input
        }
    }

    /// A sink the test keeps a handle to, so it can inspect what came out.
    #[derive(Clone, Default)]
    struct Collected(Arc<Mutex<Vec<u64>>>);

    impl Collected {
        fn items(&self) -> Vec<u64> {
            self.0.lock().expect("collector").clone()
        }
    }

    impl Sink for Collected {
        type Item = u64;

        fn accept(&mut self, item: u64) -> io::Result<()> {
            self.0.lock().expect("collector").push(item);
            Ok(())
        }
    }

    #[derive(Clone)]
    struct Failing;

    impl Sink for Failing {
        type Item = u64;

        fn accept(&mut self, _item: u64) -> io::Result<()> {
            Err(io::Error::other("disk full"))
        }
    }

    #[test]
    fn every_submitted_input_comes_out_through_the_sink() {
        let collected = Collected::default();
        let stats = Arc::new(Stats::new());
        let mut pool = WorkerPool::new(4, 2, Double, collected.clone(), Arc::clone(&stats))
            .expect("pool starts");

        for input in 1..=100 {
            pool.submit(input).expect("queue is open");
        }
        assert_eq!(pool.size(), 4);
        pool.shutdown().expect("clean shutdown");

        let mut written = collected.items();
        written.sort_unstable();
        assert_eq!(written, (2..=200).step_by(2).collect::<Vec<_>>());
    }

    #[test]
    fn a_panicking_handler_is_counted_and_the_pool_survives() {
        let collected = Collected::default();
        let stats = Arc::new(Stats::new());
        let mut pool = WorkerPool::new(1, 4, Flaky, collected.clone(), Arc::clone(&stats))
            .expect("pool starts");

        for input in 1..=10 {
            pool.submit(input).expect("queue is open");
        }
        pool.shutdown().expect("one bad record is not fatal");

        let mut written = collected.items();
        written.sort_unstable();
        assert_eq!(written, [1, 2, 3, 4, 5, 6, 8, 9, 10]);
        assert_eq!(stats.snapshot().handler_panics, 1);
    }

    #[test]
    fn a_sink_error_is_fatal_and_surfaces_from_shutdown() {
        let stats = Arc::new(Stats::new());
        let mut pool = WorkerPool::new(2, 4, Double, Failing, Arc::clone(&stats)).expect("pool");

        pool.submit(1).expect("queue is open");
        let error = pool.shutdown().expect_err("the sink failed");
        assert_eq!(error.to_string(), "disk full");
        assert!(stats.is_aborted(), "a fatal error sets the abort flag");
        assert_eq!(pool.submit(2), Err(SubmitError::Closed));
    }

    #[test]
    fn a_fatal_sink_error_releases_a_blocked_producer() {
        let mut pool =
            WorkerPool::new(1, 1, Double, Failing, Arc::new(Stats::new())).expect("pool starts");

        let mut refused = false;
        for input in 1..1000 {
            if pool.submit(input).is_err() {
                refused = true;
                break;
            }
        }
        assert!(refused, "the producer must not block forever");
        assert!(
            pool.shutdown().is_err(),
            "and the failure is still reported"
        );
    }

    #[test]
    fn shutdown_is_idempotent_and_closes_the_queue() {
        let mut pool = WorkerPool::new(1, 4, Double, Collected::default(), Arc::new(Stats::new()))
            .expect("pool starts");
        pool.submit(1).expect("queue is open");
        pool.shutdown().expect("clean shutdown");
        pool.shutdown().expect("shutting down twice is allowed");
        assert_eq!(pool.submit(2), Err(SubmitError::Closed));
        assert_eq!(pool.queued(), 0);
    }

    #[test]
    fn a_pool_without_workers_or_room_is_refused() {
        let no_workers =
            WorkerPool::new(0, 4, Double, Collected::default(), Arc::new(Stats::new()));
        assert!(matches!(no_workers, Err(PoolError::NoWorkers)));

        let no_room = WorkerPool::new(1, 0, Double, Collected::default(), Arc::new(Stats::new()));
        assert!(matches!(no_room, Err(PoolError::NoQueueCapacity)));
    }
}
