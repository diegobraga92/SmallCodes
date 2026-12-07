use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};

use thread_pool::ThreadPool;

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
    drop(pool); // drains and joins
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
