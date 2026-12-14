//! A heap-backed timer scheduler that fires due timers in deadline order and
//! honours cancellation. `now` is passed explicitly, so scheduling is perfectly
//! deterministic and testable.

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timers_fire_in_deadline_order() {
        let mut heap = TimerHeap::new();
        heap.schedule(30, 3);
        heap.schedule(10, 1);
        heap.schedule(20, 2);
        assert_eq!(heap.pending(), 3);
        assert_eq!(heap.pop_due(5), Vec::<u64>::new());
        assert_eq!(heap.pop_due(15), [1]);
        assert_eq!(heap.pop_due(100), [2, 3]);
        assert_eq!(heap.pending(), 0);
    }

    #[test]
    fn cancelled_timers_do_not_fire() {
        let mut heap = TimerHeap::new();
        heap.schedule(10, 1);
        heap.schedule(10, 2);
        heap.cancel(1);
        assert_eq!(heap.pop_due(10), [2]);
    }
}
