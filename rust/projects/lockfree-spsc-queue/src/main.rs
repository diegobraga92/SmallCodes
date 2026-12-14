//! Demo: one producer, one consumer, no locks — and a comparison against the mutex queue.

use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::Instant;

use lockfree_spsc_queue::SpscQueue;

const ITEMS: u32 = 1_000_000;

fn main() {
    let queue = Arc::new(SpscQueue::with_capacity(1024));
    let started = Instant::now();

    let producer = {
        let queue = Arc::clone(&queue);
        thread::spawn(move || {
            for value in 0..ITEMS {
                while queue.push(value).is_err() {
                    std::hint::spin_loop();
                }
            }
        })
    };

    let consumer = {
        let queue = Arc::clone(&queue);
        thread::spawn(move || {
            let mut sum = 0u64;
            let mut received = 0;
            while received < ITEMS {
                if let Some(value) = queue.pop() {
                    sum += u64::from(value);
                    received += 1;
                } else {
                    std::hint::spin_loop();
                }
            }
            sum
        })
    };

    producer.join().expect("producer");
    let sum = consumer.join().expect("consumer");
    let lockfree = started.elapsed();

    // The same workload through std's channel (a mutex-free but allocating queue) for scale.
    let (tx, rx) = mpsc::channel();
    let started = Instant::now();
    let sender = thread::spawn(move || {
        for value in 0..ITEMS {
            tx.send(value).expect("receiver alive");
        }
    });
    let receiver = thread::spawn(move || {
        let mut sum = 0u64;
        for value in rx {
            sum += u64::from(value);
        }
        sum
    });
    sender.join().expect("sender");
    let mpsc_sum = receiver.join().expect("receiver");
    let channel = started.elapsed();

    println!(
        "lock-free SPSC: {ITEMS} items, checksum {sum}, {:?}",
        lockfree
    );
    println!(
        "std mpsc:       {ITEMS} items, checksum {mpsc_sum}, {:?}",
        channel
    );
    assert_eq!(sum, mpsc_sum);
}
