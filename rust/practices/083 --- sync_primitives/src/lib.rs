//! RwLock, OnceLock, LazyLock, Barrier and Condvar.

use std::sync::{Arc, Barrier, Condvar, LazyLock, Mutex, OnceLock, RwLock};

pub struct Cache {
    values: RwLock<Vec<i32>>,
}

impl Cache {
    pub fn new() -> Self {
        Self { values: RwLock::new(Vec::new()) }
    }

    pub fn push(&self, value: i32) {
        self.values.write().unwrap().push(value);
    }

    pub fn snapshot(&self) -> Vec<i32> {
        self.values.read().unwrap().clone()
    }
}

impl Default for Cache {
    fn default() -> Self {
        Self::new()
    }
}

static CONFIG: OnceLock<&'static str> = OnceLock::new();

pub fn config() -> &'static str {
    CONFIG.get_or_init(|| "default")
}

static LAZY_LIMIT: LazyLock<usize> = LazyLock::new(|| 42);

pub fn lazy_limit() -> usize {
    *LAZY_LIMIT
}

pub fn barrier_count(workers: usize) -> usize {
    let barrier = Arc::new(Barrier::new(workers));
    let completed = Arc::new(Mutex::new(0));
    let handles: Vec<_> = (0..workers)
        .map(|_| {
            let barrier = Arc::clone(&barrier);
            let completed = Arc::clone(&completed);
            std::thread::spawn(move || {
                *completed.lock().unwrap() += 1;
                barrier.wait();
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }
    *completed.lock().unwrap()
}

pub fn wait_for_flag() -> bool {
    let pair = Arc::new((Mutex::new(false), Condvar::new()));
    let worker = Arc::clone(&pair);
    let handle = std::thread::spawn(move || {
        let (lock, signal) = &*worker;
        *lock.lock().unwrap() = true;
        signal.notify_one();
    });
    let (lock, signal) = &*pair;
    let mut ready = lock.lock().unwrap();
    while !*ready {
        ready = signal.wait(ready).unwrap();
    }
    handle.join().unwrap();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_write_lock_allows_readers() {
        let cache = Cache::new();
        cache.push(1);
        cache.push(2);
        assert_eq!(cache.snapshot(), vec![1, 2]);
    }

    #[test]
    fn once_and_lazy_are_initialised_once() {
        assert_eq!(config(), "default");
        assert_eq!(lazy_limit(), 42);
    }

    #[test]
    fn barrier_and_condvar_coordinate_threads() {
        assert_eq!(barrier_count(4), 4);
        assert!(wait_for_flag());
    }
}
