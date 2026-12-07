//! A fixed-size thread pool. Jobs are boxed closures sent over a channel; each
//! worker loops receiving and running them. Dropping the pool closes the channel
//! and joins the workers, so no work is silently abandoned.

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;

type Job = Box<dyn FnOnce() + Send + 'static>;

/// A pool of `size` worker threads.
pub struct ThreadPool {
    sender: Option<mpsc::Sender<Job>>,
    workers: Vec<thread::JoinHandle<()>>,
}

impl ThreadPool {
    pub fn new(size: usize) -> Self {
        assert!(size > 0, "pool needs at least one worker");
        let (sender, receiver) = mpsc::channel::<Job>();
        let receiver = Arc::new(Mutex::new(receiver));
        let workers = (0..size)
            .map(|_| {
                let receiver = Arc::clone(&receiver);
                thread::spawn(move || loop {
                    let job = {
                        let guard = receiver.lock().unwrap();
                        guard.recv()
                    };
                    match job {
                        Ok(run) => run(),
                        Err(_) => break,
                    }
                })
            })
            .collect();
        ThreadPool {
            sender: Some(sender),
            workers,
        }
    }

    /// Queue a closure for execution by any available worker.
    pub fn execute<F: FnOnce() + Send + 'static>(&self, job: F) {
        self.sender
            .as_ref()
            .expect("pool not shut down")
            .send(Box::new(job))
            .expect("worker pool still running");
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        drop(self.sender.take()); // close the channel so workers stop looping
        for worker in self.workers.drain(..) {
            worker.join().expect("worker panicked");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn runs_every_submitted_job() {
        let pool = ThreadPool::new(4);
        let total = Arc::new(AtomicU64::new(0));
        for _ in 0..100 {
            let total = Arc::clone(&total);
            pool.execute(move || {
                total.fetch_add(1, Ordering::Relaxed);
            });
        }
        drop(pool);
        assert_eq!(total.load(Ordering::Relaxed), 100);
    }

    #[test]
    fn jobs_can_write_shared_state() {
        let pool = ThreadPool::new(2);
        let results = Arc::new(Mutex::new(Vec::new()));
        for i in 0..10u32 {
            let results = Arc::clone(&results);
            pool.execute(move || results.lock().unwrap().push(i * i));
        }
        drop(pool);
        let mut squares = results.lock().unwrap().clone();
        squares.sort_unstable();
        assert_eq!(squares, vec![0, 1, 4, 9, 16, 25, 36, 49, 64, 81]);
    }
}
