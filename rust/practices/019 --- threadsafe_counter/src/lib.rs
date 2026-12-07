//! Sharing a counter across threads. Two styles: an atomic for a plain number,
//! and a channel-based producer/consumer where workers race to drain a shared
//! receiver.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread;

/// A lock-free counter built on `AtomicU64`.
#[derive(Default)]
pub struct AtomicCounter {
    value: AtomicU64,
}

impl AtomicCounter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&self, by: u64) {
        self.value.fetch_add(by, Ordering::Relaxed);
    }

    pub fn get(&self) -> u64 {
        self.value.load(Ordering::Relaxed)
    }
}

/// Many consumers pull integers from one channel and sum them, proving the
/// shared receiver serialises consumption correctly.
pub fn producer_consumer(items: u64, consumers: usize) -> u64 {
    let (tx, rx) = mpsc::channel::<u64>();
    let rx = Arc::new(std::sync::Mutex::new(rx));
    let total = Arc::new(AtomicU64::new(0));

    let workers: Vec<_> = (0..consumers)
        .map(|_| {
            let rx = Arc::clone(&rx);
            let total = Arc::clone(&total);
            thread::spawn(move || loop {
                let next = {
                    let guard = rx.lock().unwrap();
                    guard.recv()
                };
                match next {
                    Ok(v) => {
                        total.fetch_add(v, Ordering::Relaxed);
                    }
                    Err(_) => break,
                }
            })
        })
        .collect();

    for value in 0..items {
        tx.send(value).expect("worker pool alive while sending");
    }
    drop(tx); // closing the channel lets the workers exit
    for worker in workers {
        worker.join().unwrap();
    }
    total.load(Ordering::Relaxed)
}
