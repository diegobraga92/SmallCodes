//! Tokio timeout and cancellation primitives.

use std::future::Future;
use std::time::Duration;

use tokio::sync::watch;

pub async fn with_timeout<F>(future: F, ms: u64) -> Option<F::Output>
where
    F: Future,
{
    tokio::time::timeout(Duration::from_millis(ms), future)
        .await
        .ok()
}

async fn wait_for_cancel(mut cancel: watch::Receiver<bool>) {
    loop {
        let already_cancelled = *cancel.borrow();
        if already_cancelled {
            return;
        }
        if cancel.changed().await.is_err() {
            return;
        }
    }
}

pub async fn sleep_cancellable(ms: u64, cancel: watch::Receiver<bool>) -> bool {
    tokio::select! {
        biased;
        _ = wait_for_cancel(cancel) => false,
        _ = tokio::time::sleep(Duration::from_millis(ms)) => true,
    }
}

pub async fn run_until_shutdown<F, T>(work: F, cancel: watch::Receiver<bool>) -> Option<T>
where
    F: Future<Output = T>,
{
    tokio::select! {
        biased;
        _ = wait_for_cancel(cancel) => None,
        value = work => Some(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Instant;

    use tokio::sync::watch;

    struct DropFlag(Arc<AtomicBool>);

    impl Drop for DropFlag {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    #[tokio::test]
    async fn timeout_returns_value_when_future_finishes() {
        assert_eq!(with_timeout(async { 42 }, 100).await, Some(42));
    }

    #[tokio::test]
    async fn timeout_returns_none_and_drops_slow_future() {
        let dropped = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&dropped);
        let future = async move {
            let _guard = DropFlag(flag);
            std::future::pending::<()>().await;
        };
        assert_eq!(with_timeout(future, 20).await, None);
        assert!(dropped.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn cancellable_sleep_completes_without_cancellation() {
        let (_tx, rx) = watch::channel(false);
        assert!(sleep_cancellable(5, rx).await);
    }

    #[tokio::test]
    async fn cancellable_sleep_stops_when_signalled() {
        let (tx, rx) = watch::channel(false);
        let handle = tokio::spawn(async move { sleep_cancellable(5_000, rx).await });
        tokio::time::sleep(Duration::from_millis(20)).await;
        tx.send(true).unwrap();
        assert!(!handle.await.unwrap());
    }

    #[tokio::test]
    async fn cancellable_sleep_does_not_wait_when_already_cancelled() {
        let (_tx, rx) = watch::channel(true);
        let started = Instant::now();
        assert!(!sleep_cancellable(5_000, rx).await);
        assert!(started.elapsed() < Duration::from_millis(200));
    }

    #[tokio::test]
    async fn run_until_shutdown_returns_work_or_cancellation() {
        let (_tx, rx) = watch::channel(false);
        assert_eq!(run_until_shutdown(async { 7 }, rx).await, Some(7));

        let (tx, rx) = watch::channel(false);
        let handle = tokio::spawn(async move {
            run_until_shutdown(std::future::pending::<()>(), rx).await
        });
        tokio::time::sleep(Duration::from_millis(20)).await;
        tx.send(true).unwrap();
        assert_eq!(handle.await.unwrap(), None);
    }

    #[tokio::test]
    async fn dropped_sender_counts_as_shutdown() {
        let (tx, rx) = watch::channel(false);
        drop(tx);
        let result = run_until_shutdown(std::future::pending::<()>(), rx).await;
        assert_eq!(result, None);
    }
}

