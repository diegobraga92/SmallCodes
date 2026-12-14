//! Tokio building blocks for a concurrent service: a `Semaphore`-bounded worker
//! pool and graceful draining with `watch` + `select!`.

use std::sync::Arc;

use tokio::sync::{Semaphore, mpsc, watch};

/// Spawn one task per job but never run more than `limit` at once, then sum
/// the scaled results. The `Semaphore` is the concurrency bound.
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

/// Drain `rx` until the channel closes or a shutdown signal fires, summing
/// what it saw. Tokio's `select!` cancels the losing branch safely.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn worker_pool_sums_scaled_jobs() {
        let total = run_jobs(vec![1, 2, 3, 4, 5], 2, 10).await;
        assert_eq!(total, (1 + 2 + 3 + 4 + 5) * 10);
    }

    #[tokio::test]
    async fn empty_pool_sums_to_zero() {
        assert_eq!(run_jobs(vec![], 4, 10).await, 0);
    }

    #[tokio::test]
    async fn drains_until_channel_closes() {
        let (tx, rx) = mpsc::channel(8);
        let (_shutdown_tx, shutdown_rx) = watch::channel(false);
        for value in [1u64, 2, 3] {
            tx.send(value).await.unwrap();
        }
        drop(tx);
        assert_eq!(drain_until_shutdown(rx, shutdown_rx).await, 6);
    }

    #[tokio::test]
    async fn stops_early_on_shutdown_signal() {
        let (tx, rx) = mpsc::channel(8);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        tx.send(5).await.unwrap();
        shutdown_tx.send(true).unwrap();
        let drained = drain_until_shutdown(rx, shutdown_rx).await;
        assert!(drained == 5 || drained == 0);
    }
}