//! A streaming deduplicator whose memory is bounded by construction: two generations of remembered keys.
//!
//! * **"Unbounded exact dedupe" is a memory leak with a nicer name.** A crawler that remembers every URL it
//!   has ever seen needs more memory every day; a log pipeline that remembers every request id needs more
//!   memory every second. The way out is to bound what is remembered and to *state the loss*: this filter
//!   never wrongly suppresses a first sighting (no false positives), and it may re-emit a key that was first
//!   seen more than `2 * capacity` keys ago (bounded false negatives).
//! * **Two generations, rotated, not one set evicted per key.** `recent` fills up; when it reaches
//!   `capacity`, it becomes `previous` wholesale and `recent` starts empty. Rotating in bulk costs O(1) per
//!   rotation instead of an eviction per observation, and it gives the useful window: a key stays remembered
//!   for at least one full generation and at most two. Making `previous` a Bloom filter shrinks memory by
//!   another factor at the price of *false positives* — items dropped that were never seen, which is data
//!   loss — and that trade is deliberately not taken here.
//! * **Memory is bounded by a test, not by a comment.** `held()` never exceeds `2 * capacity`, and
//!   `Stats::peak_held` records the high-water mark so the bound is asserted over a 10 000-key stream rather
//!   than argued about.
//! * **The cycle has no special case except zero.** `capacity == 0` short-circuits to "every key is new,
//!   nothing is retained": a generational scheme whose generations are both empty would otherwise store one
//!   key per generation, and "deduplication disabled by configuration" must not leak a single key. Every
//!   other capacity falls out of `rotate_if_full`.
//! * **`contains` is a peek, not an observation.** Asking "would this be a duplicate?" must not consume the
//!   key: a caller that peeks (for logging, or for a pre-flight check) must not change what the stream does.
//!   `&self` makes that unrepresentable.

use std::collections::HashSet;
use std::hash::Hash;

/// What the filter decided about one observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// First sighting (or the key has aged out of both generations).
    New,
    /// Remembered: a duplicate of a key seen recently.
    Duplicate,
}

impl Verdict {
    pub fn is_new(self) -> bool {
        matches!(self, Verdict::New)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub new: u64,
    pub duplicates: u64,
    /// Generations retired so far: `previous` was dropped this many times.
    pub rotations: u64,
    /// Maximum of `recent.len() + previous.len()` ever observed.
    pub peak_held: usize,
}

/// Two generations of remembered keys, bounded by `capacity` each.
#[derive(Debug, Clone)]
pub struct BoundedDeduplicator<K> {
    capacity: usize,
    recent: HashSet<K>,
    previous: HashSet<K>,
    stats: Stats,
}

impl<K: Eq + Hash + Clone> BoundedDeduplicator<K> {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            recent: HashSet::with_capacity(capacity),
            previous: HashSet::new(),
            stats: Stats::default(),
        }
    }

    /// Record a key and report whether it had been seen recently.
    pub fn observe(&mut self, key: K) -> Verdict {
        if self.contains(&key) {
            self.stats.duplicates += 1;
            return Verdict::Duplicate;
        }

        self.stats.new += 1;
        if self.capacity == 0 {
            // The one explicit branch in the design: two generations of size zero cannot hold anything,
            // and "deduplication disabled" must not leak a single key.
            return Verdict::New;
        }

        self.rotate_if_full();
        self.recent.insert(key);
        self.stats.peak_held = self.stats.peak_held.max(self.held());
        Verdict::New
    }

    /// Would `observe` suppress this key? Never mutates, so a peek cannot consume a key.
    pub fn contains(&self, key: &K) -> bool {
        self.recent.contains(key) || self.previous.contains(key)
    }

    /// Retire the `recent` generation once it is full. Called *before* inserting, so `recent` never
    /// exceeds `capacity` and the `previous` generation always contains a full one.
    fn rotate_if_full(&mut self) {
        if self.recent.len() < self.capacity {
            return;
        }
        self.previous = std::mem::take(&mut self.recent);
        // `recent` keeps its allocated bucket array: the next generation is the same size, and freeing
        // and reallocating per rotation would turn a cheap bulk move into a malloc storm.
        self.recent.reserve(self.capacity);
        self.stats.rotations += 1;
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Keys currently remembered; never more than `2 * capacity`.
    pub fn held(&self) -> usize {
        self.recent.len() + self.previous.len()
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observed(filter: &mut BoundedDeduplicator<u32>, keys: &[u32]) -> Vec<Verdict> {
        keys.iter().map(|key| filter.observe(*key)).collect()
    }

    #[test]
    fn the_first_sighting_is_new_and_a_repeat_is_a_duplicate() {
        let mut filter = BoundedDeduplicator::new(4);
        assert_eq!(filter.observe(7), Verdict::New);
        assert_eq!(filter.observe(7), Verdict::Duplicate);
        assert!(!filter.observe(7).is_new());
        assert_eq!(filter.stats().new, 1);
        assert_eq!(filter.stats().duplicates, 2);
    }

    #[test]
    fn repeats_do_not_consume_the_budget() {
        let mut filter = BoundedDeduplicator::new(4);
        for _ in 0..100 {
            filter.observe(1);
        }
        assert_eq!(filter.held(), 1, "one key, remembered once");
        assert_eq!(filter.stats().rotations, 0);
    }

    #[test]
    fn a_full_generation_window_is_exact() {
        let mut filter = BoundedDeduplicator::new(3);
        assert_eq!(observed(&mut filter, &[1, 2, 3]), [Verdict::New; 3]);
        // All three are still in `recent`, and the rotation only happens on the *next* new key.
        assert_eq!(observed(&mut filter, &[1, 2, 3]), [Verdict::Duplicate; 3]);
        assert_eq!(filter.stats().rotations, 0);

        // A fourth distinct key retires the first generation; the old keys are still remembered.
        assert_eq!(filter.observe(4), Verdict::New);
        assert_eq!(filter.stats().rotations, 1);
        assert_eq!(
            observed(&mut filter, &[1, 2, 3, 4]),
            [Verdict::Duplicate; 4]
        );
    }

    #[test]
    fn two_generations_is_the_documented_limit() {
        let mut filter = BoundedDeduplicator::new(3);
        for key in [1, 2, 3] {
            filter.observe(key);
        }
        // Six further distinct keys push key 1 out of both generations.
        for key in 4..=9 {
            filter.observe(key);
        }
        assert_eq!(
            filter.stats().rotations,
            2,
            "4 retires the first generation, 7 the second"
        );
        assert_eq!(
            filter.observe(1),
            Verdict::New,
            "re-emitted after 2 * capacity new keys: the loss this design accepts"
        );
        assert!(
            filter.contains(&1),
            "and it is remembered again from now on"
        );
    }

    #[test]
    fn memory_stays_within_two_generations_over_a_long_stream() {
        let capacity = 100;
        let mut filter = BoundedDeduplicator::new(capacity);
        let mut high_water = 0;
        for key in 0..10_000u32 {
            filter.observe(key);
            high_water = high_water.max(filter.held());
            assert!(
                filter.held() <= 2 * capacity,
                "held {} keys after {key} observations",
                filter.held()
            );
        }
        assert_eq!(
            high_water,
            2 * capacity,
            "the bound is reached, and never exceeded"
        );
        assert_eq!(filter.stats().peak_held, 2 * capacity);
        assert_eq!(filter.stats().new, 10_000);
        // The last generation never rotates: the stream ends with `recent` full, so one rotation per
        // `capacity` keys minus the incomplete tail.
        assert_eq!(filter.stats().rotations, ((10_000 - 1) / capacity) as u64);
    }

    #[test]
    fn zero_capacity_remembers_nothing_and_suppresses_nothing() {
        let mut filter = BoundedDeduplicator::new(0);
        assert_eq!(observed(&mut filter, &[5, 5, 5]), [Verdict::New; 3]);
        assert_eq!(filter.held(), 0);
        assert_eq!(
            filter.stats().rotations,
            0,
            "nothing is stored, so no generation is ever retired"
        );
        assert!(!filter.contains(&5));
    }

    #[test]
    fn contains_peeks_without_consuming() {
        let mut filter = BoundedDeduplicator::new(4);
        assert!(!filter.contains(&1));
        filter.observe(1);
        let before = filter.stats();
        for _ in 0..10 {
            assert!(filter.contains(&1));
        }
        assert_eq!(filter.stats(), before, "a peek changes nothing");
        assert_eq!(
            filter.observe(1),
            Verdict::Duplicate,
            "and the key was not consumed"
        );
    }

    #[test]
    fn the_counter_total_matches_the_observations() {
        let mut filter = BoundedDeduplicator::new(5);
        let mut observations = 0;
        for round in 0..50u32 {
            // Each round revisits the previous round's keys and adds two new ones.
            for key in round.saturating_sub(3)..=round {
                filter.observe(key);
                observations += 1;
            }
        }
        let stats = filter.stats();
        assert_eq!(stats.new + stats.duplicates, observations);
        assert!(stats.duplicates > 0, "the stream did contain repeats");
    }

    #[test]
    fn agrees_with_an_unbounded_set_when_the_window_covers_the_key_space() {
        // The oracle: an unbounded `HashSet`. With `capacity == 16` and values in `0..8`, no key can age
        // out, so the bounded filter must agree on every one of 2000 seeded observations.
        let mut filter = BoundedDeduplicator::new(16);
        let mut oracle: HashSet<u32> = HashSet::new();
        let mut state = 0x0280_1201u32;
        for _ in 0..2000 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let key = state >> 16;
            let key = key % 8;
            let bounded = filter.observe(key).is_new();
            let exact = oracle.insert(key);
            assert_eq!(bounded, exact, "disagreed on key {key}");
        }
    }
}
