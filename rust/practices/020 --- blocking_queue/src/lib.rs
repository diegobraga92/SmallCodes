//! A bounded, multi-producer multi-consumer queue. One `Mutex` guards the buffer
//! and two `Condvar`s let producers wait for space and consumers wait for data;
//! `close` wakes everyone so blocked threads can exit.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};

struct Inner<T> {
    buffer: VecDeque<T>,
    capacity: usize,
    closed: bool,
}

/// A bounded blocking queue.
pub struct BoundedQueue<T> {
    inner: Mutex<Inner<T>>,
    not_full: Condvar,
    not_empty: Condvar,
}

impl<T> BoundedQueue<T> {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be positive");
        BoundedQueue {
            inner: Mutex::new(Inner {
                buffer: VecDeque::new(),
                capacity,
                closed: false,
            }),
            not_full: Condvar::new(),
            not_empty: Condvar::new(),
        }
    }

    /// Push a value, blocking while the queue is full. Returns `false` (and drops
    /// the value) if the queue is closed.
    pub fn push(&self, value: T) -> bool {
        let mut inner = self.inner.lock().unwrap();
        while inner.buffer.len() == inner.capacity && !inner.closed {
            inner = self.not_full.wait(inner).unwrap();
        }
        if inner.closed {
            return false;
        }
        inner.buffer.push_back(value);
        self.not_empty.notify_one();
        true
    }

    /// Pop a value, blocking while the queue is empty. Returns `None` once the
    /// queue is closed and drained.
    pub fn pop(&self) -> Option<T> {
        let mut inner = self.inner.lock().unwrap();
        while inner.buffer.is_empty() && !inner.closed {
            inner = self.not_empty.wait(inner).unwrap();
        }
        let value = inner.buffer.pop_front();
        self.not_full.notify_one();
        value
    }

    /// Close the queue: no new pushes are accepted and all waiters wake up.
    pub fn close(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.closed = true;
        self.not_empty.notify_all();
        self.not_full.notify_all();
    }

    pub fn len(&self) -> usize {
        self.inner.lock().unwrap().buffer.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
