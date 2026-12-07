use interior_mutability_cache::Memo;

#[test]
fn computes_each_key_once() {
    let memo: Memo<u32, u32> = Memo::new();
    assert_eq!(memo.get_or_insert_with(2, || 2 * 2), 4);
    assert_eq!(memo.get_or_insert_with(2, || unreachable!("cached")), 4);
    assert_eq!(memo.computed(), 1);
    assert_eq!(memo.len(), 1);
    assert!(!memo.is_empty());
}

#[test]
fn distinct_keys_compute_separately() {
    let memo: Memo<&str, usize> = Memo::new();
    assert_eq!(memo.get_or_insert_with("a", || 1), 1);
    assert_eq!(memo.get_or_insert_with("b", || 2), 2);
    assert_eq!(memo.get_or_insert_with("a", || 99), 1);
    assert_eq!(memo.computed(), 2);
}
