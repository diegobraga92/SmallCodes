//! A bounded MPMC queue: one mutex, two condition variables, one ring buffer.
//!
//! The shape is textbook and deliberate:
//!
//! * `push` **blocks while the queue is full**, which is where backpressure
//!   comes from. Nothing is dropped silently; a fast producer slows down.
//! * `pop` **blocks while the queue is empty**, and returns `None` only once the
//!   queue is closed *and* drained.
//! * `close` sets a flag and wakes everybody. A closed queue refuses new items
//!   but still lets a consumer drain what is inside, so a shutdown never loses
//!   records that were already accepted.
//! * One lock guards the ring and the flag together. Splitting them would allow
//!   "closed but an item arrives anyway", which is the bug the tests look for.
//!
//! Poisoning is recovered with `PoisonError::into_inner`: a panic inside one
//! worker must not turn every other thread's next lock into an error, because
//! the invariant protecting this state (a private ring plus a `bool`) cannot be
//! broken by a handler panicking elsewhere.

use std::fmt;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

use crate::ring::RingBuffer;

/// The queue is closed, so the item was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Closed;

impl fmt::Display for Closed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the queue is closed")
    }
}

impl std::error::Error for Closed {}

/// Why a non-blocking push failed; the item is handed back either way.
#[derive(Debug, PartialEq, Eq)]
pub enum TryPushError<T> {
    Full(T),
    Closed(T),
}

/// Everything the mutex protects, so one lock covers both invariants.
#[derive(Debug)]
struct State<T> {
    slots: RingBuffer<Option<T>>,
    closed: bool,
}

/// A FIFO with a fixed capacity and blocking producers and consumers.
#[derive(Debug)]
pub struct BoundedQueue<T> {
    capacity: usize,
    state: Mutex<State<T>>,
    not_full: Condvar,
    not_empty: Condvar,
}

impl<T> BoundedQueue<T> {
    /// # Panics
    ///
    /// Panics when `capacity` is zero: a queue that can never hold an item
    /// would deadlock on the first push, so it is rejected at construction.
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "a bounded queue needs a positive capacity");
        Self {
            capacity,
            state: Mutex::new(State {
                slots: RingBuffer::new(capacity),
                closed: false,
            }),
            not_full: Condvar::new(),
            not_empty: Condvar::new(),
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Locks the state, recovering from a poisoned mutex.
    fn lock(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Blocks until the item fits, then hands it to the queue.
    ///
    /// Returns [`Closed`] if the queue was closed before the item could be
    /// stored; the item is dropped in that case, which is the only alternative
    /// to blocking forever.
    pub fn push(&self, item: T) -> Result<(), Closed> {
        let mut state = self.lock();
        loop {
            if state.closed {
                return Err(Closed);
            }
            if state.slots.len() < self.capacity {
                break;
            }
            state = self
                .not_full
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        let _ = state.slots.push(Some(item));
        drop(state);
        self.not_empty.notify_one();
        Ok(())
    }

    /// Blocks until an item is available or the queue is closed and empty.
    pub fn pop(&self) -> Option<T> {
        let mut state = self.lock();
        loop {
            if let Some(Some(item)) = state.slots.pop_front() {
                drop(state);
                self.not_full.notify_one();
                return Some(item);
            }
            if state.closed {
                return None;
            }
            state = self
                .not_empty
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Never blocks: either the item goes in or it comes back with a reason.
    pub fn try_push(&self, item: T) -> Result<(), TryPushError<T>> {
        let mut state = self.lock();
        if state.closed {
            return Err(TryPushError::Closed(item));
        }
        if state.slots.len() == self.capacity {
            return Err(TryPushError::Full(item));
        }
        let _ = state.slots.push(Some(item));
        drop(state);
        self.not_empty.notify_one();
        Ok(())
    }

    /// Returns `None` for "nothing available right now", closed or not.
    pub fn try_pop(&self) -> Option<T> {
        let mut state = self.lock();
        let popped = state.slots.pop_front().flatten();
        if popped.is_some() {
            drop(state);
            self.not_full.notify_one();
        }
        popped
    }

    /// Refuses new items and wakes every waiter.
    ///
    /// Idempotent, so both a worker that hit a fatal sink error and the owner
    /// that shuts down normally can call it.
    pub fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        drop(state);
        self.not_full.notify_all();
        self.not_empty.notify_all();
    }

    pub fn len(&self) -> usize {
        self.lock().slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn is_closed(&self) -> bool {
        self.lock().closed
    }

    /// Takes everything that is queued right now, oldest first.
    pub fn drain(&self) -> Vec<T> {
        let mut state = self.lock();
        let mut items = Vec::with_capacity(state.slots.len());
        while let Some(item) = state.slots.pop_front().flatten() {
            items.push(item);
        }
        drop(state);
        self.not_full.notify_all();
        items
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    /// Long enough that a blocked thread has certainly parked, short enough
    /// that a failing test still finishes quickly.
    const PARKED: Duration = Duration::from_millis(150);
    /// Only bounds the *positive* wait, so it never makes a test flaky.
    const ARRIVED: Duration = Duration::from_secs(5);

    #[test]
    fn fifo_order_survives_many_wraps() {
        let queue = BoundedQueue::new(3);
        let mut received = Vec::new();
        for value in 0..10 {
            queue.push(value).expect("room after pop");
            received.push(queue.pop().expect("just pushed"));
        }
        assert_eq!(received, (0..10).collect::<Vec<_>>());
        assert!(queue.is_empty());
        assert_eq!(queue.capacity(), 3);
    }

    #[test]
    fn push_blocks_while_full() {
        let queue = Arc::new(BoundedQueue::new(1));
        queue.push(1).expect("empty queue");
        let (sender, receiver) = mpsc::channel();
        let producer = {
            let queue = Arc::clone(&queue);
            thread::spawn(move || sender.send(queue.push(2)).expect("report"))
        };

        assert!(
            receiver.recv_timeout(PARKED).is_err(),
            "a full queue must hold its producer"
        );
        assert_eq!(queue.pop(), Some(1), "making room releases the producer");
        assert_eq!(receiver.recv_timeout(ARRIVED), Ok(Ok(())));
        producer.join().expect("producer");
        assert_eq!(queue.pop(), Some(2));
    }

    #[test]
    fn pop_blocks_while_empty() {
        let queue = Arc::new(BoundedQueue::new(2));
        let (sender, receiver) = mpsc::channel();
        let consumer = {
            let queue = Arc::clone(&queue);
            thread::spawn(move || sender.send(queue.pop()).expect("report"))
        };

        assert!(
            receiver.recv_timeout(PARKED).is_err(),
            "an empty queue must hold its consumer"
        );
        queue.push(7).expect("empty queue");
        assert_eq!(receiver.recv_timeout(ARRIVED), Ok(Some(7)));
        consumer.join().expect("consumer");
    }

    #[test]
    fn close_wakes_a_blocked_pusher_with_closed() {
        let queue = Arc::new(BoundedQueue::new(1));
        queue.push(1).expect("empty queue");
        let (sender, receiver) = mpsc::channel();
        let producer = {
            let queue = Arc::clone(&queue);
            thread::spawn(move || sender.send(queue.push(2)).expect("report"))
        };

        assert!(receiver.recv_timeout(PARKED).is_err());
        queue.close();
        assert_eq!(receiver.recv_timeout(ARRIVED), Ok(Err(Closed)));
        producer.join().expect("producer");
        assert_eq!(queue.pop(), Some(1), "the stored item survived the close");
        assert_eq!(queue.pop(), None, "and the queue is now spent");
    }

    #[test]
    fn close_wakes_a_blocked_consumer_with_none() {
        let queue = Arc::new(BoundedQueue::<u32>::new(1));
        let (sender, receiver) = mpsc::channel();
        let consumer = {
            let queue = Arc::clone(&queue);
            thread::spawn(move || sender.send(queue.pop()).expect("report"))
        };

        assert!(receiver.recv_timeout(PARKED).is_err());
        queue.close();
        assert_eq!(receiver.recv_timeout(ARRIVED), Ok(None));
        consumer.join().expect("consumer");
    }

    #[test]
    fn a_closed_queue_still_drains_what_it_holds() {
        let queue = BoundedQueue::new(4);
        for value in 1..=3 {
            queue.push(value).expect("room");
        }
        queue.close();
        assert!(queue.is_closed());
        assert_eq!(queue.drain(), [1, 2, 3], "close is not a flush");
        assert_eq!(queue.pop(), None);
        assert_eq!(queue.push(4), Err(Closed), "but it refuses new items");
    }

    #[test]
    fn try_push_reports_full_then_closed_and_never_blocks() {
        let queue = BoundedQueue::new(1);
        queue.try_push(1).expect("empty queue");
        assert_eq!(queue.try_push(2), Err(TryPushError::Full(2)));
        assert_eq!(queue.try_pop(), Some(1));
        assert_eq!(queue.try_pop(), None, "empty, but still open");
        queue.close();
        assert_eq!(queue.try_push(3), Err(TryPushError::Closed(3)));
    }

    #[test]
    #[should_panic(expected = "a bounded queue needs a positive capacity")]
    fn a_zero_capacity_queue_is_refused() {
        let _ = BoundedQueue::<u8>::new(0);
    }
}
