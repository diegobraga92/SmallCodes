//! Top-k frequent values: a counting map, then a **bounded** heap of size `k`.
//!
//! * **Two passes, not one.** Counting is O(n) with a `HashMap`; selecting is O(d log k) where `d`
//!   is the number of distinct values. The obvious alternative -- sort everything by count -- is
//!   O(d log d) and, for the k = 10 case this exists for, most of that work is thrown away.
//! * **The heap is a min-heap of the current best `k`.** Keep the *smallest* of the winners on top, so
//!   a value that beats it pops it. A max-heap would need the whole input first, which is the full
//!   sort in disguise.
//! * **Ties are broken by value, ascending, and that is part of the contract.** Without a tie-break
//!   the output depends on `HashMap` iteration order, which is randomised per process -- the test
//!   that runs the same input twice and compares would fail on a Tuesday.
//! * **A reference implementation ships next to it.** `top_k_frequent_by_sort` is two lines
//!   (`sort_by` and `truncate`) and obviously correct; the heap version is the one worth using. The
//!   seeded cross-check asserts they agree on 500 samples, which is what makes "the fast one is also
//!   correct" a test rather than a hope.
//! * **The heap's ordering is the inverse of the output ordering, on *both* keys.** The output is
//!   count descending then value ascending, so the element to evict is count ascending then value
//!   *descending* -- `Reverse((count, Reverse(value)))`. Inverting only the count keeps the wrong
//!   side of every tie, which is the bug the cross-check test caught in the first version of this
//!   file, and the reason the reference implementation exists.
//! * **`k == 0` and an empty input are ordinary answers.** An empty result, not a panic: a caller
//!   that computes `k` from configuration should not have to special-case zero.
//! * **Negative and repeated values are ordinary too.** The key is `i64`, the count is `usize`, and
//!   the ordering is on the count first and the value second, so `i64`'s ordering is only ever used
//!   as a tie-break -- where it is exactly what a caller expects.

use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, HashMap};

/// One result row: the value and how often it occurred.
pub type Counted = (usize, i64);

/// The `k` most frequent values, ordered by count descending and then by value ascending.
pub fn top_k_frequent(values: &[i64], k: usize) -> Vec<Counted> {
    if k == 0 || values.is_empty() {
        return Vec::new();
    }

    let mut counts: HashMap<i64, usize> = HashMap::new();
    for value in values {
        *counts.entry(*value).or_insert(0) += 1;
    }

    // A `BinaryHeap` is a max-heap and we need the *worst* of the current winners on top, so both
    // keys are inverted: `Reverse` on the count, and `Reverse` on the value too -- because among
    // equal counts the *largest* value is the one that loses. Getting the second inversion wrong
    // keeps the wrong side of every tie, which is exactly what the cross-check test caught here.
    let mut heap: BinaryHeap<Reverse<(usize, Reverse<i64>)>> = BinaryHeap::with_capacity(k);
    for (value, count) in counts {
        heap.push(Reverse((count, Reverse(value))));
        if heap.len() > k {
            heap.pop();
        }
    }

    let mut result: Vec<Counted> = heap
        .into_iter()
        .map(|Reverse((count, Reverse(value)))| (count, value))
        .collect();
    sort_desc(&mut result);
    result
}

/// The reference implementation: count, sort everything, truncate. O(d log d).
pub fn top_k_frequent_by_sort(values: &[i64], k: usize) -> Vec<Counted> {
    if k == 0 || values.is_empty() {
        return Vec::new();
    }
    let mut counts: HashMap<i64, usize> = HashMap::new();
    for value in values {
        *counts.entry(*value).or_insert(0) += 1;
    }
    let mut result: Vec<Counted> = counts
        .into_iter()
        .map(|(value, count)| (count, value))
        .collect();
    sort_desc(&mut result);
    result.truncate(k);
    result
}

/// Count descending, then value ascending: the one place the output order is defined.
fn sort_desc(rows: &mut [Counted]) {
    rows.sort_by(|left, right| match right.0.cmp(&left.0) {
        Ordering::Equal => left.1.cmp(&right.1),
        other => other,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_orders_by_frequency() {
        let values = [1, 1, 1, 2, 2, 3];
        assert_eq!(top_k_frequent(&values, 2), [(3, 1), (2, 2)]);
        assert_eq!(top_k_frequent(&values, 3), [(3, 1), (2, 2), (1, 3)]);
    }

    #[test]
    fn ties_are_broken_by_value_ascending() {
        let values = [5, 4, 3, 5, 4, 3];
        assert_eq!(
            top_k_frequent(&values, 3),
            [(2, 3), (2, 4), (2, 5)],
            "all counts equal, so the value decides"
        );
        assert_eq!(
            top_k_frequent_by_sort(&values, 3),
            top_k_frequent(&values, 3)
        );
    }

    #[test]
    fn more_k_than_distinct_values_returns_everything() {
        let values = [7, 7, 8];
        assert_eq!(top_k_frequent(&values, 10), [(2, 7), (1, 8)]);
    }

    #[test]
    fn zero_k_and_empty_input_are_empty_not_panics() {
        assert!(top_k_frequent(&[1, 2, 3], 0).is_empty());
        assert!(top_k_frequent(&[], 5).is_empty());
        assert!(top_k_frequent_by_sort(&[], 5).is_empty());
    }

    #[test]
    fn negative_values_are_ordinary_keys() {
        let values = [-1, -1, -2];
        assert_eq!(top_k_frequent(&values, 1), [(2, -1)]);
    }

    #[test]
    fn the_bounded_heap_agrees_with_the_sort_reference() {
        // A seeded LCG, not <random>: the same 500 samples on every run, so a failure reproduces.
        let mut state = 0x1234_5678u32;
        let mut values = Vec::new();
        for _ in 0..500 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            // 40 distinct values, so ties are common and the tie-break is exercised.
            values.push(i64::from(state % 40) - 20);
        }

        for k in [1, 3, 10, 40, 100] {
            assert_eq!(
                top_k_frequent(&values, k),
                top_k_frequent_by_sort(&values, k),
                "the heap and the sort disagree for k = {k}"
            );
        }
    }

    #[test]
    fn a_single_repeated_value_is_the_whole_answer() {
        assert_eq!(top_k_frequent(&[9; 100], 3), [(100, 9)]);
    }

    #[test]
    fn the_output_is_independent_of_the_map_order() {
        let values: Vec<i64> = (0..50).flat_map(|value| [value, value]).collect();
        let first = top_k_frequent(&values, 5);
        let second = top_k_frequent(&values, 5);
        assert_eq!(first, second);
        assert_eq!(first, [(2, 0), (2, 1), (2, 2), (2, 3), (2, 4)]);
    }
}
