use macros_and_advanced_types::{assert_between, dot, Numbers, Store};

#[test]
fn macro_accepts_in_range_values() {
    assert_between!(5, 1, 10);
    assert_between!(-3, -10, 0);
    assert_between!(0, 0, 0);
}

#[test]
#[should_panic(expected = "is not within")]
fn macro_rejects_out_of_range() {
    assert_between!(11, 1, 10);
}

#[test]
fn const_generic_dot_product() {
    assert_eq!(dot([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), 32.0);
    assert_eq!(dot([2.0], [3.0]), 6.0);
    assert_eq!(dot([0.0; 4], [1.0, 2.0, 3.0, 4.0]), 0.0);
}

#[test]
fn gat_store_borrows_and_summarises() {
    let numbers = Numbers(vec![10, 20, 12]);
    assert_eq!(numbers.iter().copied().max(), Some(20));
    assert_eq!(numbers.total(), 42);
}
