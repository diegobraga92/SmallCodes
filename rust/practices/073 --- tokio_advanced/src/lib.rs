//! JoinSet, select!, timeouts and cancellation-safe orchestration.

use std::future::Future;
use std::time::Duration;
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};

pub async fn sum_parallel(values: Vec<u64>) -> u64 {
    let mut set = JoinSet::new();
    for value in values {
        set.spawn(async move { value * value });
    }
    let mut total = 0;
    while let Some(result) = set.join_next().await {
        total += result.expect("worker task must not panic");
    }
    total
}

pub async fn with_timeout<F, T>(duration: Duration, future: F) -> Result<T, &'static str>
where
    F: Future<Output = T>,
{
    timeout(duration, future).await.map_err(|_| "timed out")
}

pub async fn first_ready() -> &'static str {
    tokio::select! {
        _ = sleep(Duration::from_millis(50)) => "slow",
        _ = std::future::ready(()) => "fast",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn joinset_collects_every_result() {
        assert_eq!(sum_parallel(vec![1, 2, 3, 4]).await, 30);
    }

    #[tokio::test]
    async fn timeout_returns_an_error() {
        let result = with_timeout(Duration::from_millis(5), sleep(Duration::from_millis(50))).await;
        assert_eq!(result, Err("timed out"));
    }

    #[tokio::test]
    async fn select_chooses_the_ready_branch() {
        assert_eq!(first_ready().await, "fast");
    }
}
