//! A counter shared across threads: atomics, and the ordering question.
//!
//! The API is trivial; the interview is about *why* one `fetch_add` replaces a
//! mutex, and whether `Ordering::Relaxed` is a bug or a considered choice. It is a
//! choice here, and the comment on `inc` says exactly what it would take to stop
//! being one.

use std::sync::atomic::{AtomicUsize, Ordering};

/// A monotonically increasing counter any number of threads may increment.
///
/// `AtomicUsize` rather than `Mutex<usize>`: an increment is a single `lock xadd`,
/// while the mutex costs an acquire/release pair and may park a thread. Under high
/// contention the *cache line* becomes the bottleneck -- every core fights for
/// exclusive ownership of it -- which is why production counters shard; see the
/// README.
#[derive(Debug, Default)]
pub struct Counter {
    count: AtomicUsize,
}

impl Counter {
    /// A counter at zero.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one.
    pub fn inc(&self) {
        // why: `Relaxed` is enough *because this counter is the only shared state*.
        // Relaxed still guarantees one total modification order per atomic, so no
        // increment is lost; it only drops ordering *between* this counter and
        // other memory. If the count were used as a "the data is ready" flag, that
        // is exactly the ordering you need and this would be a data race in
        // disguise -- `fetch_add(1, Release)` plus `load(Acquire)` would be the fix.
        self.count.fetch_add(1, Ordering::Relaxed);
    }

    /// Adds `delta`.
    pub fn inc_by(&self, delta: usize) {
        self.count.fetch_add(delta, Ordering::Relaxed);
    }

    /// The current value. It is a snapshot: another thread may increment
    /// immediately after the load.
    pub fn get(&self) -> usize {
        self.count.load(Ordering::Relaxed)
    }
}

fn main() {
    let counter = Counter::new();

    // why: `thread::scope` instead of `Arc`. The counter is `Sync`, so scoped
    // threads can borrow it directly; `Arc` is only needed when the counter must
    // outlive the threads that use it.
    std::thread::scope(|scope| {
        for _ in 0..10 {
            scope.spawn(|| {
                for _ in 0..1_000 {
                    counter.inc();
                }
            });
        }
    });

    println!("final count: {}", counter.get());
}

#[cfg(test)]
mod tests {
    use super::Counter;
    use std::sync::Arc;

    #[test]
    fn starts_at_zero() {
        assert_eq!(Counter::new().get(), 0);
    }

    #[test]
    fn increments_from_one_thread() {
        let counter = Counter::new();
        counter.inc();
        counter.inc();
        assert_eq!(counter.get(), 2);

        counter.inc_by(40);
        assert_eq!(counter.get(), 42);
    }

    #[test]
    fn ten_threads_do_not_lose_increments() {
        // The failure this guards against is a lost update: with `+=` on a plain
        // field (or a `Relaxed` load/store pair) the total comes out below 10 000
        // and the number varies per run.
        let counter = Arc::new(Counter::new());
        let handles: Vec<_> = (0..10)
            .map(|_| {
                let counter = Arc::clone(&counter);
                std::thread::spawn(move || {
                    for _ in 0..1_000 {
                        counter.inc();
                    }
                })
            })
            .collect();

        for handle in handles {
            handle.join().expect("worker panicked");
        }

        assert_eq!(counter.get(), 10_000);
    }

    #[test]
    fn a_scoped_thread_can_borrow_the_counter() {
        // No `Arc`: `Counter` is `Sync`, so `&Counter` is `Send`.
        let counter = Counter::new();
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| counter.inc_by(25));
            }
        });
        assert_eq!(counter.get(), 100);
    }

    #[test]
    fn inc_by_is_additive_in_any_order() {
        let counter = Counter::new();
        std::thread::scope(|scope| {
            scope.spawn(|| counter.inc_by(3));
            scope.spawn(|| counter.inc_by(5));
            scope.spawn(|| counter.inc_by(7));
        });
        assert_eq!(counter.get(), 15);
    }
}
