//! Heap-driven selection and merging. A min-heap is the trick in both cases: it
//! lets a bounded buffer keep track of the "biggest of the small", so we never
//! sort everything just to find a few leaders.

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
    // Order by descending frequency, then descending value.
    result.sort_by_key(|&v| Reverse((counts[&v], v)));
    result
}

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
