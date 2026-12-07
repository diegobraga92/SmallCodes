//! A tour of standard synchronisation types: `OnceLock` for one-time global
//! init, `RwLock` for many readers / one writer, and `Barrier` to make threads
//! wait for each other at a rendezvous.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Barrier, OnceLock, RwLock};
use std::thread;

static SHARED: OnceLock<u32> = OnceLock::new();

/// Initialise a process-wide value exactly once and return it.
pub fn shared_value() -> u32 {
    *SHARED.get_or_init(|| (1..=4).product::<u32>())
}

/// A counter that allows concurrent readers and exclusive writers.
#[derive(Default)]
pub struct CountingLock {
    value: RwLock<u64>,
}

impl CountingLock {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&self, by: u64) {
        let mut guard = self.value.write().unwrap();
        *guard += by;
    }

    pub fn read(&self) -> u64 {
        *self.value.read().unwrap()
    }
}

/// Spin up `threads` workers that each increment a shared counter and then wait
/// at a barrier. Because every thread increments *before* the barrier, the value
/// observed after the barrier is always `threads`.
pub fn barrier_round(threads: usize) -> u64 {
    let barrier = Arc::new(Barrier::new(threads));
    let counter = Arc::new(AtomicU64::new(0));
    let handles: Vec<_> = (0..threads)
        .map(|_| {
            let barrier = Arc::clone(&barrier);
            let counter = Arc::clone(&counter);
            thread::spawn(move || {
                counter.fetch_add(1, Ordering::SeqCst);
                barrier.wait();
                counter.load(Ordering::SeqCst)
            })
        })
        .collect();
    let observed: Vec<u64> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(observed.iter().all(|&v| v == threads as u64));
    counter.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn once_lock_initialises_once() {
        assert_eq!(shared_value(), 24);
        assert_eq!(shared_value(), 24);
    }

    #[test]
    fn rwlock_allows_concurrent_writers() {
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
}
