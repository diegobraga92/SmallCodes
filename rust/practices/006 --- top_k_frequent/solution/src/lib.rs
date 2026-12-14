//! Top-K frequent values with a bounded min-heap, so we never sort everything
//! just to find a few leaders.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// The `k` most frequent values, most frequent first. Ties are broken by value
/// so the output is deterministic.
pub fn top_k_frequent(values: &[i64], k: usize) -> Vec<i64> {
    if k == 0 {
        return Vec::new();
    }
    let mut counts: HashMap<i64, usize> = HashMap::new();
    for &v in values {
        *counts.entry(v).or_insert(0) += 1;
    }
    // Min-heap keyed by (count, value); keep only the k largest.
    let mut heap: BinaryHeap<Reverse<(usize, i64)>> = BinaryHeap::new();
    for (&value, &count) in &counts {
        heap.push(Reverse((count, value)));
        if heap.len() > k {
            heap.pop();
        }
    }
    let mut result: Vec<i64> = heap.into_iter().map(|Reverse((_, v))| v).collect();
    result.sort_by_key(|&v| Reverse((counts[&v], v)));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_by_frequency_then_value() {
        let values = [1, 1, 1, 2, 2, 3];
        assert_eq!(top_k_frequent(&values, 2), [1, 2]);
        assert_eq!(top_k_frequent(&values, 0), Vec::<i64>::new());
    }

    #[test]
    fn handles_ties_deterministically() {
        let values = [4, 4, 5, 5, 6];
        assert_eq!(top_k_frequent(&values, 2), [5, 4]);
    }

    #[test]
    fn k_larger_than_distinct_returns_all() {
        let values = [1, 2, 3];
        let mut result = top_k_frequent(&values, 10);
        result.sort();
        assert_eq!(result, [1, 2, 3]);
    }
}
