//! Cancellation with timeout, select! and JoinHandle::abort.

use std::future::Future;
use std::time::Duration;
use tokio::time::{sleep, timeout};

#[derive(Debug, PartialEq, Eq)]
pub enum CancelError {
    TimedOut,
    Aborted,
}

pub async fn with_timeout<F, T>(duration: Duration, future: F) -> Result<T, CancelError>
where
    F: Future<Output = T>,
{
    timeout(duration, future).await.map_err(|_| CancelError::TimedOut)
}

pub async fn abort_after(duration: Duration) -> Result<(), CancelError> {
    let handle = tokio::spawn(async move {
        sleep(Duration::from_millis(100)).await;
    });
    sleep(duration).await;
    handle.abort();
    match handle.await {
        Ok(()) => Ok(()),
        Err(error) if error.is_cancelled() => Err(CancelError::Aborted),
        Err(_) => Err(CancelError::Aborted),
    }
}

pub async fn race() -> &'static str {
    tokio::select! {
        _ = sleep(Duration::from_millis(100)) => "slow",
        _ = std::future::ready(()) => "fast",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn timeout_cancels_slow_future() {
        let result = with_timeout(Duration::from_millis(5), sleep(Duration::from_millis(50))).await;
        assert_eq!(result, Err(CancelError::TimedOut));
    }

    #[tokio::test]
    async fn abort_is_distinct_from_success() {
        assert_eq!(abort_after(Duration::from_millis(5)).await, Err(CancelError::Aborted));
    }

    #[tokio::test]
    async fn select_prefers_the_ready_branch() {
        assert_eq!(race().await, "fast");
    }
}
