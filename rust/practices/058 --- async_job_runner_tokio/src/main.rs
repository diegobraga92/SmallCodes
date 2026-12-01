//! Demo: 12 jobs, at most 3 at a time, with a fake "dependency" that yields instead of sleeping.

use async_job_runner_tokio::JobRunner;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::task::JoinSet;

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() {
    let runner = Arc::new(JobRunner::new(3));
    let in_flight = Arc::new(AtomicUsize::new(0));
    let mut tasks = JoinSet::new();

    for id in 1..=12u32 {
        let runner = Arc::clone(&runner);
        let in_flight = Arc::clone(&in_flight);
        tasks.spawn(async move {
            runner
                .run(|| async move {
                    let now = in_flight.fetch_add(1, Ordering::Relaxed) + 1;
                    println!("job {id:>2} starts (in flight: {now})");
                    for _ in 0..64 {
                        tokio::task::yield_now().await;
                    }
                    in_flight.fetch_sub(1, Ordering::Relaxed);
                    if id % 5 == 0 {
                        Err(format!("job {id} failed"))
                    } else {
                        Ok(id)
                    }
                })
                .await
        });
    }

    let mut ok = 0;
    let mut failed = 0;
    while let Some(joined) = tasks.join_next().await {
        match joined.expect("task") {
            Ok(_) => ok += 1,
            Err(_) => failed += 1,
        }
    }

    println!("\n{ok} succeeded, {failed} failed");
    println!("stats: {:?}", runner.stats());
    println!(
        "permits free: {} of {}",
        runner.available(),
        runner.max_concurrent()
    );
}
