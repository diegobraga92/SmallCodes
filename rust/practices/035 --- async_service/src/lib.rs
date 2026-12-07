//! Capstone: the moving parts of an async service on Tokio — bounded work via a
//! `Semaphore`, graceful shutdown with `watch` + `select!`, cancellation with
//! `timeout`, and an `async fn` trait.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{mpsc, watch, Semaphore};

/// Run every job on its own task, but never more than `limit` at once, and sum
/// the (scaled) results. The `Semaphore` is the concurrency bound.
pub async fn run_jobs(jobs: Vec<u64>, limit: usize, scale: u64) -> u64 {
    let permits = Arc::new(Semaphore::new(limit));
    let mut handles = Vec::with_capacity(jobs.len());
    for job in jobs {
        let permits = Arc::clone(&permits);
        handles.push(tokio::spawn(async move {
            let _permit = permits.acquire().await.expect("semaphore never closed");
            job * scale
        }));
    }
    let mut total = 0;
    for handle in handles {
        total += handle.await.expect("job task panicked");
    }
    total
}

/// Drain `rx` until it closes or a shutdown signal fires, summing what it saw.
pub async fn drain_until_shutdown(
    mut rx: mpsc::Receiver<u64>,
    mut shutdown: watch::Receiver<bool>,
) -> u64 {
    let mut total = 0;
    loop {
        tokio::select! {
            maybe = rx.recv() => match maybe {
                Some(value) => total += value,
                None => break,
            },
            _ = wait_for_shutdown(&mut shutdown) => break,
        }
    }
    total
}

async fn wait_for_shutdown(shutdown: &mut watch::Receiver<bool>) {
    loop {
        if *shutdown.borrow() {
            return;
        }
        if shutdown.changed().await.is_err() {
            return;
        }
    }
}

/// Run `future`, returning its output or `None` if it exceeds `ms` milliseconds.
/// This is cooperative cancellation: the future is dropped when the timeout wins.
pub async fn with_timeout<F>(future: F, ms: u64) -> Option<F::Output>
where
    F: Future,
{
    tokio::time::timeout(Duration::from_millis(ms), future)
        .await
        .ok()
}

/// An async trait implemented with native `async fn` (no `async_trait` crate).
pub trait AsyncCompute {
    fn compute(&self, x: u64) -> impl Future<Output = u64> + Send;
}

/// Doubles its input asynchronously.
pub struct Doubler;

impl AsyncCompute for Doubler {
    async fn compute(&self, x: u64) -> u64 {
        x * 2
    }
}
