//! A bounded blocking queue: `Mutex<VecDeque<T>>` plus two condition variables.
//!
//! The point of the exercise is the coordination, not the buffer. Two conditions,
//! not one: producers wait on `not_full`, consumers wait on `not_empty`, and each
//! side notifies only the side that can make progress. Waiting in a `while` loop
//! (never a single `if`) because `Condvar` is allowed to wake spuriously.
//!
//! Two decisions are about failure, and they are most of the retrofit:
//!
//! * a poisoned lock is *recovered* (`into_inner`) rather than propagated: one
//!   panicking producer should not wedge every other thread in the process;
//! * a capacity of zero is refused at construction rather than accepted and then
//!   never able to hold anything.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

/// A FIFO queue that blocks producers when full and consumers when empty.
pub struct BoundedQueue<T> {
    capacity: usize,
    inner: Mutex<VecDeque<T>>,
    /// Signalled when an item leaves the queue.
    not_full: Condvar,
    /// Signalled when an item enters the queue.
    not_empty: Condvar,
}

impl<T> BoundedQueue<T> {
    /// Creates a queue holding at most `capacity` items.
    ///
    /// # Panics
    ///
    /// Panics when `capacity == 0`: nothing could ever be pushed, so every
    /// producer would block forever on an empty queue that can never accept it.
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be greater than zero");
        Self {
            capacity,
            inner: Mutex::new(VecDeque::with_capacity(capacity)),
            not_full: Condvar::new(),
            not_empty: Condvar::new(),
        }
    }

    /// The bound on stored items.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Locks the buffer, recovering from a poisoned mutex.
    ///
    /// why: `unwrap()` here turns one panicking producer into a permanent outage --
    /// every later lock returns `Err`, so every consumer panics too. The queue's
    /// invariant is "a `VecDeque` of at most `capacity` items", and a panic inside a
    /// previous critical section cannot leave it half-updated (the only mutation is
    /// `push_back`/`pop_front`), so the data is still usable.
    fn lock(&self) -> MutexGuard<'_, VecDeque<T>> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Pushes `item`, blocking while the queue is full.
    pub fn push(&self, item: T) {
        let mut queue = self.lock();
        while queue.len() == self.capacity {
            // why: `while`, not `if` -- spurious wake-ups are allowed, and a second
            // producer can win the race for the freed slot between the notify and
            // this thread re-acquiring the lock.
            queue = self
                .not_full
                .wait(queue)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        queue.push_back(item);
        drop(queue);
        // why: notify *after* unlocking. Notifying while holding the lock is
        // correct but forces the woken thread to block immediately on the lock we
        // are about to release anyway.
        self.not_empty.notify_one();
    }

    /// Pops the oldest item, blocking while the queue is empty.
    pub fn pop(&self) -> T {
        let mut queue = self.lock();
        while queue.is_empty() {
            queue = self
                .not_empty
                .wait(queue)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        let item = queue.pop_front().expect("non-empty after the wait loop");
        drop(queue);
        self.not_full.notify_one();
        item
    }

    /// Pushes without blocking; returns the item back when the queue is full.
    ///
    /// Returning the value (rather than `false`) means nothing is lost and the
    /// caller keeps ownership: the alternative `Result<(), T>` is what this is.
    pub fn try_push(&self, item: T) -> Result<(), T> {
        let mut queue = self.lock();
        if queue.len() == self.capacity {
            return Err(item);
        }
        queue.push_back(item);
        drop(queue);
        self.not_empty.notify_one();
        Ok(())
    }

    /// Pops without blocking; `None` when the queue is empty.
    pub fn try_pop(&self) -> Option<T> {
        let mut queue = self.lock();
        let item = queue.pop_front()?;
        drop(queue);
        self.not_full.notify_one();
        Some(item)
    }

    /// Items currently stored. A snapshot: another thread may change it
    /// immediately after the load.
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    /// True when the queue is empty at this instant.
    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }
}

fn main() {
    let demo = BoundedQueue::new(2);

    demo.try_push("a").expect("room for one");
    demo.try_push("b").expect("room for two");
    assert_eq!(demo.try_push("c"), Err("c"), "full");
    println!("{} items, first out: {:?}", demo.len(), demo.try_pop());

    // One producer, one consumer, in a scope so nothing needs `Arc`. `queue` is a
    // `&BoundedQueue<u32>`, which is `Copy`, so both closures can capture it.
    let numbers = BoundedQueue::new(2);
    let queue = &numbers;

    std::thread::scope(|scope| {
        let producer = scope.spawn(move || {
            for value in 0..5u32 {
                queue.push(value);
            }
        });
        let consumer = scope.spawn(move || (0..5).map(|_| queue.pop()).collect::<Vec<_>>());

        producer.join().expect("producer");
        println!("consumed {:?}", consumer.join().expect("consumer"));
    });
}

#[cfg(test)]
mod tests {
    use super::BoundedQueue;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn try_push_respects_capacity() {
        let queue = BoundedQueue::new(2);
        assert!(queue.try_push("a").is_ok());
        assert!(queue.try_push("b").is_ok());
        assert_eq!(queue.try_push("c"), Err("c"), "full must hand the item back");
        assert_eq!(queue.len(), 2);
        assert_eq!(queue.capacity(), 2);
    }

    #[test]
    fn try_pop_drains_in_fifo_order() {
        let queue = BoundedQueue::new(4);
        for value in 1..=3 {
            queue.try_push(value).expect("room");
        }
        assert_eq!(queue.try_pop(), Some(1));
        assert_eq!(queue.try_pop(), Some(2));
        assert_eq!(queue.try_pop(), Some(3));
        assert_eq!(queue.try_pop(), None);
        assert!(queue.is_empty());
    }

    #[test]
    fn interleaved_push_and_pop_keeps_fifo_order() {
        let queue = BoundedQueue::new(2);
        queue.try_push(1).expect("room");
        queue.try_push(2).expect("room");
        assert_eq!(queue.try_pop(), Some(1));
        // The freed slot is reused; order must still be 2 then 3.
        queue.try_push(3).expect("room after a pop");
        assert_eq!(queue.try_pop(), Some(2));
        assert_eq!(queue.try_pop(), Some(3));
    }

    #[test]
    fn capacity_one_holds_a_single_item() {
        let queue = BoundedQueue::new(1);
        assert!(queue.try_push(1).is_ok());
        assert_eq!(queue.try_push(2), Err(2));
        assert_eq!(queue.try_pop(), Some(1));
        assert!(queue.try_push(3).is_ok());
    }

    #[test]
    fn one_consumer_receives_every_item_from_two_producers() {
        // Capacity 3 is smaller than either producer's output, so both of them
        // must actually block and be woken -- the coordination, not just the buffer.
        let queue = BoundedQueue::new(3);
        // `&BoundedQueue<u32>` is `Copy`, so both producer closures can capture it.
        let shared = &queue;

        std::thread::scope(|scope| {
            for producer in 0..2u32 {
                scope.spawn(move || {
                    for index in 0..100u32 {
                        shared.push(producer * 1_000 + index);
                    }
                });
            }

            let mut total = 0u32;
            for _ in 0..200 {
                total += shared.pop();
            }
            // 0..100 = 4 950, 1 000..1 100 = 104 950.
            assert_eq!(total, 109_900);
        });

        assert!(queue.is_empty());
    }

    #[test]
    fn pop_blocks_until_an_item_arrives() {
        let queue = BoundedQueue::new(1);
        let (tx, rx) = mpsc::channel();

        std::thread::scope(|scope| {
            scope.spawn(|| tx.send(queue.pop()).expect("test receiver"));

            // Long enough for the consumer to be parked in `pop`; the assertion is
            // that nothing has arrived yet, not that a specific time elapsed.
            std::thread::sleep(Duration::from_millis(20));
            assert!(rx.try_recv().is_err(), "pop returned before an item existed");

            queue.push(42);
            assert_eq!(
                rx.recv_timeout(Duration::from_secs(5)).expect("pop completed"),
                42
            );
        });
    }

    #[test]
    fn push_blocks_when_full_and_resumes_after_a_pop() {
        let queue = BoundedQueue::new(1);
        queue.try_push(1).expect("room");
        let (tx, rx) = mpsc::channel();

        std::thread::scope(|scope| {
            scope.spawn(|| {
                queue.push(2);
                tx.send(()).expect("test receiver");
            });

            std::thread::sleep(Duration::from_millis(20));
            assert!(
                rx.try_recv().is_err(),
                "the second push must have blocked while full"
            );

            assert_eq!(queue.pop(), 1);
            rx.recv_timeout(Duration::from_secs(5))
                .expect("producer resumed");
        });

        assert_eq!(queue.pop(), 2);
    }

    #[test]
    #[should_panic(expected = "capacity must be greater than zero")]
    fn zero_capacity_is_rejected() {
        // Accepting it would mean every push blocks forever on a queue that can
        // never accept an item.
        let _queue: BoundedQueue<u8> = BoundedQueue::new(0);
    }
}
