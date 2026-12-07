use heaps_topk::{merge_k_sorted, top_k_frequent};

#[test]
fn top_k_orders_by_frequency_then_value() {
    let values = [1, 1, 1, 2, 2, 3];
    assert_eq!(top_k_frequent(&values, 2), [1, 2]);
    assert_eq!(top_k_frequent(&values, 0), Vec::<i64>::new());
}

#[test]
fn top_k_handles_ties_deterministically() {
    // 4 and 5 each appear twice; larger value wins on the tie.
    let values = [4, 4, 5, 5, 6];
    assert_eq!(top_k_frequent(&values, 2), [5, 4]);
}

#[test]
fn merges_sorted_streams() {
    let streams = vec![vec![1, 4, 7], vec![2, 5, 8], vec![3, 6, 9]];
    assert_eq!(merge_k_sorted(&streams), (1..=9).collect::<Vec<_>>());
}

#[test]
fn merge_handles_empty_and_ragged() {
    let streams = vec![vec![], vec![10], vec![1, 100]];
    assert_eq!(merge_k_sorted(&streams), [1, 10, 100]);
    assert_eq!(merge_k_sorted(&[]), Vec::<i64>::new());
}
