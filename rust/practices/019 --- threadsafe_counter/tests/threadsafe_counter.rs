use std::sync::Arc;
use std::thread;

use threadsafe_counter::{AtomicCounter, producer_consumer};

#[test]
fn atomic_counter_survives_concurrent_adds() {
    let counter = Arc::new(AtomicCounter::new());
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let counter = Arc::clone(&counter);
            thread::spawn(move || {
                for _ in 0..1_000 {
                    counter.add(1);
                }
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }
    assert_eq!(counter.get(), 8_000);
}

#[test]
fn producers_and_consumers_partition_the_work() {
    let total = producer_consumer(1_000, 4);
    assert_eq!(total, (0..1_000).sum::<u64>());
}

#[test]
fn single_consumer_drains_everything() {
    assert_eq!(producer_consumer(10, 1), 45);
    assert_eq!(producer_consumer(0, 3), 0);
}
