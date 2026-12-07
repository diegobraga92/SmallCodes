use async_service::{drain_until_shutdown, run_jobs, with_timeout, AsyncCompute, Doubler};
use tokio::sync::{mpsc, watch};
use tokio::time::{sleep, Duration};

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
    drop(tx); // closing the channel ends the loop
    assert_eq!(drain_until_shutdown(rx, shutdown_rx).await, 6);
}

#[tokio::test]
async fn stops_early_on_shutdown_signal() {
    let (tx, rx) = mpsc::channel(8);
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    tx.send(5).await.unwrap();
    // Signal shutdown before the channel closes.
    shutdown_tx.send(true).unwrap();
    let drained = drain_until_shutdown(rx, shutdown_rx).await;
    // We saw the queued item (or none) but definitely stopped; never hangs.
    assert!(drained == 5 || drained == 0);
}

#[tokio::test]
async fn timeout_cancels_slow_work() {
    let slow = sleep(Duration::from_millis(50));
    assert_eq!(with_timeout(slow, 1_000).await, Some(()));
    let too_slow = sleep(Duration::from_millis(1_000));
    assert_eq!(with_timeout(too_slow, 5).await, None);
}

#[tokio::test]
async fn async_trait_computes() {
    let doubler = Doubler;
    assert_eq!(doubler.compute(21).await, 42);
}
