//! Time-driven behaviour without a real clock: a heap-backed scheduler that
//! fires due timers in deadline order, and a debouncer that collapses a burst of
//! events into a single action once things go quiet. Both take `now` explicitly.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};

/// Schedules `(deadline, id)` pairs and returns those due at a given tick.
#[derive(Default)]
pub struct TimerHeap {
    timers: BinaryHeap<Reverse<(u64, u64)>>,
    cancelled: HashSet<u64>,
}

impl TimerHeap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn schedule(&mut self, deadline: u64, id: u64) {
        self.timers.push(Reverse((deadline, id)));
    }

    /// Cancel a pending timer by id (a no-op if it already fired).
    pub fn cancel(&mut self, id: u64) {
        self.cancelled.insert(id);
    }

    /// Pop every timer whose deadline is `<= now`, in deadline order. Cancelled
    /// timers are silently skipped.
    pub fn pop_due(&mut self, now: u64) -> Vec<u64> {
        let mut fired = Vec::new();
        while let Some(&Reverse((deadline, id))) = self.timers.peek() {
            if deadline > now {
                break;
            }
            self.timers.pop();
            if self.cancelled.remove(&id) {
                continue;
            }
            fired.push(id);
        }
        fired
    }

    pub fn pending(&self) -> usize {
        self.timers.len()
    }
}

/// Fires once, `window` ticks after the most recent recorded event.
#[derive(Debug)]
pub struct Debouncer {
    window: u64,
    last: Option<u64>,
}

impl Debouncer {
    pub fn new(window: u64) -> Self {
        Debouncer { window, last: None }
    }

    /// Record an event at tick `now`, resetting the quiet-period clock.
    pub fn record(&mut self, now: u64) {
        self.last = Some(now);
    }

    /// Returns `true` exactly once, when `now` is at least `window` ticks past
    /// the last recorded event.
    pub fn take_due(&mut self, now: u64) -> bool {
        match self.last {
            Some(last) if now >= last + self.window => {
                self.last = None;
                true
            }
            _ => false,
        }
    }
}
