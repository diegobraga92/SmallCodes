//! Merge many already-sorted streams into one sorted stream using a heap of
//! per-stream cursors.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Merge several already-sorted vectors into one sorted vector.
pub fn merge_k_sorted(streams: &[Vec<i64>]) -> Vec<i64> {
    // Each heap item is (value, stream_index); we track a cursor per stream.
    let mut heap: BinaryHeap<Reverse<(i64, usize)>> = BinaryHeap::new();
    let mut cursors = vec![0usize; streams.len()];
    for (i, stream) in streams.iter().enumerate() {
        if let Some(&first) = stream.first() {
            heap.push(Reverse((first, i)));
        }
    }
    let mut merged = Vec::new();
    while let Some(Reverse((value, i))) = heap.pop() {
        merged.push(value);
        cursors[i] += 1;
        if let Some(&next) = streams[i].get(cursors[i]) {
            heap.push(Reverse((next, i)));
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_sorted_streams() {
        let streams = vec![vec![1, 4, 7], vec![2, 5, 8], vec![3, 6, 9]];
        assert_eq!(merge_k_sorted(&streams), (1..=9).collect::<Vec<_>>());
    }

    #[test]
    fn handles_empty_and_ragged() {
        let streams = vec![vec![], vec![10], vec![1, 100]];
        assert_eq!(merge_k_sorted(&streams), [1, 10, 100]);
        assert_eq!(merge_k_sorted(&[]), Vec::<i64>::new());
    }
}
