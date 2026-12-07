use std::sync::Arc;
use std::thread;

use sync_primitives::{barrier_round, shared_value, CountingLock};

#[test]
fn once_lock_initialises_once() {
    assert_eq!(shared_value(), 24);
    assert_eq!(shared_value(), 24); // second call returns the cached value
}

#[test]
fn rwlock_allows_concurrent_readers_and_writers() {
    let lock = Arc::new(CountingLock::new());
    let writers: Vec<_> = (0..4)
        .map(|_| {
            let lock = Arc::clone(&lock);
            thread::spawn(move || {
                for _ in 0..250 {
                    lock.add(1);
                }
            })
        })
        .collect();
    for w in writers {
        w.join().unwrap();
    }
    assert_eq!(lock.read(), 1_000);
}

#[test]
fn barrier_synchronises_all_threads() {
    assert_eq!(barrier_round(4), 4);
    assert_eq!(barrier_round(1), 1);
}
