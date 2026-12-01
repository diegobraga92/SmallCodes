//! Demo: a drain shutdown, a cancel shutdown, and a job that asks the pool to stop.

use graceful_shutdown_service::{Policy, WorkerPool};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

fn main() {
    // --- Drain: a fixed batch of work that must finish -------------------------------
    let pool = WorkerPool::new(3, Policy::Drain);
    let done = Arc::new(AtomicUsize::new(0));
    for id in 0..6 {
        let done = Arc::clone(&done);
        pool.submit(move || {
            println!(
                "  job {id} on {:?}",
                thread::current().name().unwrap_or("unnamed")
            );
            done.fetch_add(1, Ordering::SeqCst);
        })
        .expect("the pool is accepting");
    }
    let report = pool.shutdown(Duration::from_secs(10));
    println!("\ndrain: {report:?}");
    println!(
        "  accounted for: {} (ran {})",
        report.is_accounted_for(),
        done.load(Ordering::SeqCst)
    );

    // --- Cancel: one slow job in flight, a queue behind it --------------------------
    let pool = WorkerPool::new(1, Policy::Cancel);
    let release = Arc::new(AtomicUsize::new(0));
    let started = Arc::new(AtomicUsize::new(0));
    let (slow, began) = (Arc::clone(&release), Arc::clone(&started));
    pool.submit(move || {
        began.store(1, Ordering::SeqCst);
        // A slow job: spins until the main thread bumps the flag.
        while slow.load(Ordering::SeqCst) == 0 {
            thread::yield_now();
        }
        println!("  slow job finished");
    })
    .expect("accepted");
    // Wait until it is *in flight*: a job still in the queue when `Cancel` fires is a dropped job, and that
    // difference is exactly what this demo is about.
    while started.load(Ordering::SeqCst) == 0 {
        thread::yield_now();
    }
    for id in 0..4 {
        pool.submit(move || println!("  queued job {id} ran"))
            .expect("accepted");
    }
    // Stop first, then let the in-flight job finish: the queue is dropped, not run.
    pool.request_stop();
    release.store(1, Ordering::SeqCst);
    let report = pool.shutdown(Duration::from_secs(5));
    println!("\ncancel: {report:?}");
    println!("  accounted for: {}", report.is_accounted_for());

    // --- A job that decides to stop -----------------------------------------------
    let pool = WorkerPool::new(1, Policy::Drain);
    let handle = pool.handle();
    pool.submit(move || {
        println!("\n  the job itself asks the pool to stop");
        handle.request_stop();
    })
    .expect("accepted");
    let report = pool.shutdown(Duration::from_secs(5));
    println!(
        "stop-from-job: {report:?} (no deadlock: timed_out = {})",
        report.timed_out
    );
}
