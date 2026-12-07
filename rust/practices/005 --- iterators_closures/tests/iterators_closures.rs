use iterators_closures::*;

#[test]
fn countdown_yields_expected() {
    let seen: Vec<u32> = Countdown::new(3).collect();
    assert_eq!(seen, [3, 2, 1]);
    assert_eq!(Countdown::new(0).count(), 0);
    assert_eq!(Countdown::new(5).size_hint(), (5, Some(5)));
}

#[test]
fn fibonacci_is_lazy() {
    let first: Vec<u64> = Fibonacci::default().take(8).collect();
    assert_eq!(first, [0, 1, 1, 2, 3, 5, 8, 13]);
}

#[test]
fn closures_are_values() {
    let add5 = make_adder(5);
    let add_neg = make_adder(-2);
    assert_eq!(add5(10), 15);
    assert_eq!(add_neg(10), 8);
}

#[test]
fn adapters_filter_and_map() {
    assert_eq!(evens_times_three(&[1, 2, 3, 4]), [6, 12]);
}

#[test]
fn scan_builds_running_totals() {
    assert_eq!(running_total(&[1, 2, 3, 4]), [1, 3, 6, 10]);
}

#[test]
fn windows_sum_pairs() {
    assert_eq!(pairwise_sums(&[1, 2, 3, 4]), [3, 5, 7]);
    assert_eq!(pairwise_sums(&[7]), Vec::<i64>::new());
}
