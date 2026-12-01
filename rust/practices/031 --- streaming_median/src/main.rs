//! Streaming median from two heaps.
//!
//! The invariant is the whole algorithm: `lower` holds the smaller half as a
//! max-heap, `upper` holds the larger half as a min-heap, their sizes differ by at
//! most one, and `lower` is the larger when the count is odd -- so an odd count has
//! its median sitting at the top of `lower`. Insert is O(log n) and median is O(1),
//! which is the point: a median computed by re-sorting on every insert is
//! O(n log n) per step.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A grow-only multiset that reports its median after every insert.
#[derive(Debug, Default)]
pub struct MedianFinder {
    /// Smaller half. A max-heap, so `peek` is the largest of the low half.
    lower: BinaryHeap<i32>,
    /// Larger half. `Reverse` turns the max-heap into a min-heap, so `peek` is the
    /// smallest of the high half.
    upper: BinaryHeap<Reverse<i32>>,
}

impl MedianFinder {
    /// An empty finder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of values inserted so far.
    pub fn len(&self) -> usize {
        self.lower.len() + self.upper.len()
    }

    /// True before the first insert.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Inserts `value`, keeping the two halves balanced.
    pub fn insert(&mut self, value: i32) {
        // why: push-then-rebalance instead of comparing against the current
        // medians and branching four ways. Every value goes into `lower`, the
        // largest of `lower` moves to `upper`, and one comes back if `upper`
        // overtook. Same O(log n), one path instead of four cases to get wrong.
        self.lower.push(value);
        if let Some(largest_low) = self.lower.pop() {
            self.upper.push(Reverse(largest_low));
        }
        if self.upper.len() > self.lower.len() {
            if let Some(Reverse(smallest_high)) = self.upper.pop() {
                self.lower.push(smallest_high);
            }
        }
    }

    /// The median, or `None` when nothing has been inserted.
    ///
    /// `Option` rather than `f64::NAN` or a panic: an empty stream has no median,
    /// and a `NaN` would propagate silently through every downstream average.
    pub fn median(&self) -> Option<f64> {
        let low = *self.lower.peek()?;
        // why: average only when the halves are the *same size* -- that is the even
        // case. When `lower` holds one extra, its top is the median by itself;
        // averaging there reported 2.5 for `[1, 2, 3]`, which the oracle test
        // caught on its first run.
        match self.upper.peek() {
            Some(Reverse(high)) if self.lower.len() == self.upper.len() => {
                // ... and convert both sides *before* adding: `(a + b) as f64 / 2.0`
                // overflows `i32` when both are large -- a panic in debug, a wrap in
                // release, for a value that is then halved.
                Some((f64::from(low) + f64::from(*high)) / 2.0)
            }
            _ => Some(f64::from(low)),
        }
    }
}

fn main() {
    let mut finder = MedianFinder::new();
    println!("empty -> {:?}", finder.median());
    for value in [5, 15, 1, 3] {
        finder.insert(value);
        println!("after {value:>2} -> {:.1}", finder.median().unwrap());
    }
}

#[cfg(test)]
mod tests {
    use super::MedianFinder;

    #[test]
    fn an_empty_stream_has_no_median() {
        let finder = MedianFinder::new();
        assert_eq!(finder.median(), None);
        assert!(finder.is_empty());
    }

    #[test]
    fn the_median_moves_by_half_steps() {
        let mut finder = MedianFinder::new();
        for (value, expected) in [(1, 1.0), (2, 1.5), (3, 2.0), (4, 2.5)] {
            finder.insert(value);
            assert_eq!(finder.median(), Some(expected), "after {value}");
        }
    }

    #[test]
    fn unsorted_input_tracks_the_running_median() {
        let mut finder = MedianFinder::new();
        let expected = [5.0, 10.0, 5.0, 4.0];
        for (value, want) in [5, 15, 1, 3].into_iter().zip(expected) {
            finder.insert(value);
            assert_eq!(finder.median(), Some(want));
        }
    }

    #[test]
    fn negative_values_work() {
        let mut finder = MedianFinder::new();
        let expected = [-5.0, -7.5, -5.0];
        for (value, want) in [-5, -10, -3].into_iter().zip(expected) {
            finder.insert(value);
            assert_eq!(finder.median(), Some(want));
        }
    }

    #[test]
    fn duplicates_are_counted_not_collapsed() {
        let mut finder = MedianFinder::new();
        for _ in 0..3 {
            finder.insert(2);
            assert_eq!(finder.median(), Some(2.0));
        }
        assert_eq!(finder.len(), 3);
    }

    #[test]
    fn the_two_halves_never_overflow() {
        // `i32::MAX + i32::MAX` wraps in `i32`; the conversion happens first.
        let mut finder = MedianFinder::new();
        finder.insert(i32::MAX);
        finder.insert(i32::MAX);
        assert_eq!(finder.median(), Some(f64::from(i32::MAX)));

        let mut extremes = MedianFinder::new();
        extremes.insert(i32::MAX);
        extremes.insert(i32::MIN);
        assert_eq!(extremes.median(), Some(-0.5));
    }

    #[test]
    fn matches_a_sorted_oracle_after_every_insert() {
        // Deterministic pseudo-random values: no dev-dependency, reproducible on
        // failure, and it checks the invariant after every step rather than once.
        let mut state: u64 = 0x1234_5678_9abc_def0;
        let mut values = Vec::new();
        let mut finder = MedianFinder::new();

        for _ in 0..200 {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let value = ((state >> 33) % 1000) as i32 - 500;
            values.push(value);
            finder.insert(value);

            let mut sorted = values.clone();
            sorted.sort_unstable();
            let mid = sorted.len() / 2;
            let expected = if sorted.len() % 2 == 1 {
                f64::from(sorted[mid])
            } else {
                (f64::from(sorted[mid - 1]) + f64::from(sorted[mid])) / 2.0
            };
            assert_eq!(finder.median(), Some(expected), "n = {}", values.len());
        }
    }
}
