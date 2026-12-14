//! Running median of a stream in O(log n) per element using two heaps: a
//! max-heap for the lower half and a min-heap for the upper half, kept within
//! one element of each other.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Tracks the median of every number added so far.
#[derive(Default)]
pub struct MedianFinder {
    /// Max-heap (Rust `BinaryHeap` is a max-heap) of the smaller values.
    low: BinaryHeap<i64>,
    /// Min-heap of the larger values.
    high: BinaryHeap<Reverse<i64>>,
}

impl MedianFinder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, value: i64) {
        match self.low.peek() {
            Some(&max_low) if value <= max_low => self.low.push(value),
            _ => self.high.push(Reverse(value)),
        }
        self.rebalance();
    }

    fn rebalance(&mut self) {
        if self.low.len() > self.high.len() + 1 {
            let moved = self.low.pop().unwrap();
            self.high.push(Reverse(moved));
        } else if self.high.len() > self.low.len() {
            let Reverse(moved) = self.high.pop().unwrap();
            self.low.push(moved);
        }
    }

    /// The median, or `None` when no numbers have been added.
    pub fn median(&self) -> Option<f64> {
        if self.low.is_empty() {
            return None;
        }
        if self.low.len() > self.high.len() {
            Some(*self.low.peek().unwrap() as f64)
        } else {
            let lo = *self.low.peek().unwrap() as f64;
            let hi = self.high.peek().unwrap().0 as f64;
            Some((lo + hi) / 2.0)
        }
    }

    pub fn len(&self) -> usize {
        self.low.len() + self.high.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_of_empty_is_none() {
        let finder = MedianFinder::new();
        assert_eq!(finder.median(), None);
        assert!(finder.is_empty());
    }

    #[test]
    fn odd_and_even_counts() {
        let mut finder = MedianFinder::new();
        for v in [5, 15, 1, 3] {
            finder.add(v);
        }
        assert_eq!(finder.median(), Some(4.0));
        finder.add(8);
        assert_eq!(finder.median(), Some(5.0));
        assert_eq!(finder.len(), 5);
    }

    #[test]
    fn matches_bruteforce_on_sequence() {
        let stream = [7, 1, 9, 3, 5, 11, 2];
        let mut finder = MedianFinder::new();
        let mut seen = Vec::new();
        for &v in &stream {
            finder.add(v);
            seen.push(v);
            seen.sort();
            let expected = if seen.len() % 2 == 1 {
                seen[seen.len() / 2] as f64
            } else {
                let mid = seen.len() / 2;
                (seen[mid - 1] + seen[mid]) as f64 / 2.0
            };
            assert_eq!(finder.median(), Some(expected), "after adding {v}");
        }
    }
}
