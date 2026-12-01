//! A timer wheel built on a binary heap: `schedule` / `cancel` / `advance`, ordered by `(deadline, seq)`.
//!
//! * **Time is advanced, not slept.** The scheduler owns a `now` that only `advance_to`/`advance_by` can move,
//!   so a test for "fires after 30 s but not at 29 s" runs in microseconds and cannot be flaky. `main.rs` is the
//!   only place a real clock is read, and even there it feeds the same `advance_to`.
//! * **The key is `(deadline, sequence)`, never the payload.** Two timers due at the same millisecond must fire
//!   in scheduling order — that is what makes delivery deterministic — so the heap needs a manual `Ord` that
//!   ignores the payload entirely. Deriving `Ord` would require `T: Ord` (payloads are closures and channel
//!   senders) and would order equal deadlines by payload, which is meaningless.
//! * **Cancellation is lazy.** `cancel` records the id and returns; the heap entry stays until it reaches the
//!   top. Deleting from the middle of a binary heap is O(n) to find plus O(log n) to repair, and a repeating
//!   timer with a short period would pay it constantly. The cost is tombstones: the heap can hold cancelled
//!   entries, which is why `pending()` exists, `compact()` is public, and `next_deadline` prunes as it peeks
//!   (that is why it takes `&mut self`).
//! * **`next_deadline` is the sleep primitive.** A runtime loop does `let Some(t) = scheduler.next_deadline()
//!   else { block }; sleep_until(t)`; a scheduler that cannot answer "when is the next thing" is a list, not a
//!   timer. Cancelled entries at the top would make that answer wrong, so the peek prunes first.
//! * **Deadlines saturate.** `now + delay` near `u64::MAX` must not wrap into the past and fire immediately.

use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, HashSet};

/// Milliseconds on the scheduler's own clock.
pub type Millis = u64;
/// Identifies a scheduled timer for `cancel`.
pub type TimerId = u64;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub scheduled: u64,
    pub fired: u64,
    pub cancelled: u64,
    /// Cancelled entries discarded without firing (by `advance`, `next_deadline` or `compact`).
    pub skipped: u64,
    /// High-water mark of `pending()`.
    pub peak_pending: usize,
}

struct Entry<T> {
    deadline: Millis,
    /// Monotonic scheduling order: the tie-break for equal deadlines.
    seq: u64,
    id: TimerId,
    payload: T,
}

impl<T> PartialEq for Entry<T> {
    fn eq(&self, other: &Self) -> bool {
        // why: only the key matters, so a heap of `Entry<T>` needs no `T: Ord`.
        (self.deadline, self.seq) == (other.deadline, other.seq)
    }
}

impl<T> Eq for Entry<T> {}

impl<T> PartialOrd for Entry<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for Entry<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.deadline
            .cmp(&other.deadline)
            .then(self.seq.cmp(&other.seq))
    }
}

/// Min-heap of pending timers, advanced by hand.
pub struct Scheduler<T> {
    now: Millis,
    /// `Reverse` because `BinaryHeap` is a max-heap: pop must yield the earliest deadline.
    heap: BinaryHeap<Reverse<Entry<T>>>,
    /// Ids cancelled but not yet reached: their entries are still in the heap, as tombstones.
    cancelled: HashSet<TimerId>,
    /// Ids whose entries are still in the heap: what lets `cancel` answer "unknown or already fired".
    live: HashSet<TimerId>,
    next_id: TimerId,
    next_seq: u64,
    stats: Stats,
}

impl<T> Scheduler<T> {
    pub fn new(start: Millis) -> Self {
        Self {
            now: start,
            heap: BinaryHeap::new(),
            cancelled: HashSet::new(),
            live: HashSet::new(),
            next_id: 0,
            next_seq: 0,
            stats: Stats::default(),
        }
    }

    pub fn now(&self) -> Millis {
        self.now
    }

    /// Schedules `payload` to fire at `now + delay`.
    pub fn schedule_in(&mut self, delay: Millis, payload: T) -> TimerId {
        self.schedule_at(self.now.saturating_add(delay), payload)
    }

    /// Schedules at an absolute deadline. A deadline in the past fires on the next `advance`, which is what
    /// "run this as soon as possible" has to mean.
    pub fn schedule_at(&mut self, deadline: Millis, payload: T) -> TimerId {
        let id = self.next_id;
        self.next_id += 1;
        let seq = self.next_seq;
        self.next_seq += 1;

        self.heap.push(Reverse(Entry {
            deadline,
            seq,
            id,
            payload,
        }));
        self.live.insert(id);
        self.stats.scheduled += 1;
        self.stats.peak_pending = self.stats.peak_pending.max(self.pending());
        id
    }

    /// Lazy cancellation: returns `false` if the id is unknown or has already fired.
    pub fn cancel(&mut self, id: TimerId) -> bool {
        if !self.live.remove(&id) {
            return false;
        }
        self.cancelled.insert(id);
        self.stats.cancelled += 1;
        true
    }

    /// Advances to `now` and returns every timer that became due, in `(deadline, seq)` order.
    pub fn advance_to(&mut self, now: Millis) -> Vec<(TimerId, T)> {
        // why: time does not go backwards. Accepting a smaller `now` would either fire nothing (a silent bug in
        // the caller) or rewind deadlines; refusing the move keeps `now` monotonic by contract.
        if now < self.now {
            return Vec::new();
        }
        self.now = now;

        let mut fired = Vec::new();
        loop {
            let due = self
                .heap
                .peek()
                .is_some_and(|Reverse(entry)| entry.deadline <= self.now);
            if !due {
                break;
            }
            let Reverse(entry) = self.heap.pop().expect("peeked a moment ago");
            if self.cancelled.remove(&entry.id) {
                self.stats.skipped += 1;
                continue; // a tombstone: never delivered
            }
            self.live.remove(&entry.id);
            self.stats.fired += 1;
            fired.push((entry.id, entry.payload));
        }

        self.compact_if_worthwhile();
        fired
    }

    /// Advances by `delta` milliseconds.
    pub fn advance_by(&mut self, delta: Millis) -> Vec<(TimerId, T)> {
        self.advance_to(self.now.saturating_add(delta))
    }

    /// The earliest deadline of a live timer, pruning cancelled tombstones from the top first.
    ///
    /// `&mut self` on purpose: a cancelled entry sits at the top of the heap, and the only way to look past it
    /// is to pop it.
    pub fn next_deadline(&mut self) -> Option<Millis> {
        loop {
            let Reverse(entry) = self.heap.peek()?;
            if !self.cancelled.contains(&entry.id) {
                return Some(entry.deadline);
            }
            let Reverse(entry) = self.heap.pop().expect("peeked a moment ago");
            self.cancelled.remove(&entry.id);
            self.stats.skipped += 1;
        }
    }

    /// Pending timers: heap entries minus the tombstones still sitting in it.
    pub fn pending(&self) -> usize {
        self.heap.len() - self.cancelled.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending() == 0
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// Rebuilds the heap without tombstones; returns how many entries were dropped.
    pub fn compact(&mut self) -> usize {
        let dropped = self.cancelled.len();
        if dropped == 0 {
            return 0;
        }
        let entries: Vec<Entry<T>> = self
            .heap
            .drain()
            .map(|Reverse(entry)| entry)
            .filter(|entry| !self.cancelled.contains(&entry.id))
            .collect();
        self.heap = entries.into_iter().map(Reverse).collect();
        self.cancelled.clear();
        self.stats.skipped += dropped as u64;
        dropped
    }

    /// `why`: without this, a service that cancels and re-arms a 10 ms timer keeps every cancelled entry until it
    /// reaches the top of the heap, so the heap grows even though `pending()` stays small.
    fn compact_if_worthwhile(&mut self) {
        if self.cancelled.len() * 2 > self.heap.len() + 8 {
            self.compact();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Payloads are `&'static str` tags so the firing order is readable in an assertion.
    fn tags(fired: Vec<(TimerId, &'static str)>) -> Vec<&'static str> {
        fired.into_iter().map(|(_, tag)| tag).collect()
    }

    #[test]
    fn timers_fire_in_deadline_order() {
        let mut scheduler = Scheduler::new(0);
        scheduler.schedule_in(30, "c");
        scheduler.schedule_in(10, "a");
        scheduler.schedule_in(20, "b");

        assert!(scheduler.advance_by(9).is_empty(), "nothing is due yet");
        assert_eq!(tags(scheduler.advance_by(1)), ["a"], "a is due at 10");
        assert_eq!(tags(scheduler.advance_to(100)), ["b", "c"]);
    }

    #[test]
    fn equal_deadlines_fire_in_scheduling_order() {
        let mut scheduler = Scheduler::new(0);
        scheduler.schedule_in(5, "first");
        scheduler.schedule_in(5, "second");
        scheduler.schedule_in(5, "third");
        assert_eq!(tags(scheduler.advance_to(5)), ["first", "second", "third"]);
    }

    #[test]
    fn cancelling_before_the_deadline_suppresses_the_timer() {
        let mut scheduler = Scheduler::new(0);
        let keep = scheduler.schedule_in(10, "keep");
        let drop_me = scheduler.schedule_in(10, "drop");
        scheduler.schedule_in(10, "keep-too");

        assert!(scheduler.cancel(drop_me));
        assert!(
            !scheduler.cancel(drop_me),
            "the second cancel finds nothing"
        );
        let fired = scheduler.advance_to(10);
        let keep_id = fired[0].0;
        assert_eq!(tags(fired), ["keep", "keep-too"]);
        assert_eq!(keep_id, keep, "ids survive ordering");
        assert_eq!(scheduler.stats().cancelled, 1);
        assert_eq!(scheduler.stats().skipped, 1, "the tombstone was discarded");
        assert_eq!(scheduler.stats().fired, 2);
    }

    #[test]
    fn cancelling_after_firing_is_refused() {
        let mut scheduler = Scheduler::new(0);
        let id = scheduler.schedule_in(1, "gone");
        assert_eq!(tags(scheduler.advance_to(5)), ["gone"]);
        assert!(!scheduler.cancel(id), "it already fired");
        assert_eq!(scheduler.stats().cancelled, 0);
    }

    #[test]
    fn next_deadline_skips_tombstones() {
        let mut scheduler = Scheduler::new(1_000);
        let early = scheduler.schedule_in(5, "early");
        scheduler.schedule_in(50, "late");
        assert_eq!(scheduler.next_deadline(), Some(1_005));

        scheduler.cancel(early);
        assert_eq!(
            scheduler.next_deadline(),
            Some(1_050),
            "the cancelled entry was pruned to answer correctly"
        );
        assert_eq!(scheduler.pending(), 1);
    }

    #[test]
    fn a_deadline_in_the_past_fires_on_the_next_advance() {
        let mut scheduler = Scheduler::new(100);
        scheduler.schedule_at(50, "overdue");
        assert_eq!(
            tags(scheduler.advance_by(0)),
            ["overdue"],
            "even a zero-length advance"
        );
    }

    #[test]
    fn advancing_backwards_is_a_no_op() {
        let mut scheduler = Scheduler::new(100);
        scheduler.schedule_in(10, "later");
        assert!(scheduler.advance_to(50).is_empty(), "time never rewinds");
        assert_eq!(scheduler.now(), 100, "and the clock did not move");
        assert_eq!(tags(scheduler.advance_to(110)), ["later"]);
    }

    #[test]
    fn deadlines_saturate_instead_of_wrapping() {
        let mut scheduler = Scheduler::new(u64::MAX - 10);
        scheduler.schedule_in(1_000, "end-of-time");
        assert_eq!(
            scheduler.next_deadline(),
            Some(u64::MAX),
            "wrapping would put this in the past"
        );
        assert!(scheduler.advance_to(u64::MAX - 5).is_empty());
        assert_eq!(tags(scheduler.advance_to(u64::MAX)), ["end-of-time"]);
    }

    #[test]
    fn compacting_reclaims_tombstones() {
        let mut scheduler = Scheduler::new(0);
        let ids: Vec<TimerId> = (0..100).map(|n| scheduler.schedule_in(1_000, n)).collect();
        for id in &ids[..90] {
            scheduler.cancel(*id);
        }
        assert_eq!(scheduler.pending(), 10, "pending never counts tombstones");

        let dropped = scheduler.compact();
        assert_eq!(dropped, 90);
        assert_eq!(
            scheduler.compact(),
            0,
            "a second compaction has nothing to do"
        );
        let fired = scheduler.advance_to(1_000);
        assert_eq!(fired.len(), 10, "only the ten live timers were delivered");
        assert_eq!(fired[0].1, 90, "the survivors are the timers 90..100");
        assert_eq!(scheduler.pending(), 0);
    }

    #[test]
    fn a_thousand_timers_fire_in_a_sorted_stream() {
        // Seeded LCG so the schedule is identical on every run, and the assertion is on the whole stream.
        let mut scheduler = Scheduler::new(0);
        let mut state = 0x0350_1201u32;
        let mut delays: Vec<Millis> = Vec::new();
        for seq in 0..1_000u64 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let delay = u64::from(state >> 16) % 500;
            scheduler.schedule_in(delay, seq);
            delays.push(delay);
        }
        // The oracle: every scheduled `(delay, seq)` sorted, which is exactly the fire order by contract.
        let mut expected: Vec<(Millis, u64)> =
            delays.iter().copied().zip(0..1_000u64).collect::<Vec<_>>();
        expected.sort_unstable();

        let fired: Vec<(Millis, u64)> = scheduler
            .advance_to(500)
            .into_iter()
            .map(|(_, seq)| (delays[seq as usize], seq))
            .collect();
        assert_eq!(fired, expected, "every timer fired exactly once, in order");
        assert_eq!(scheduler.stats().fired, 1_000);
        assert!(scheduler.is_empty());
    }
}
