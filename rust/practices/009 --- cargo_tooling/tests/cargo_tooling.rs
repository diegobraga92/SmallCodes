use cargo_tooling::{approx_eq, mean, sum_iter, sum_reference};

#[test]
fn sums_agree_table_driven() {
    let cases: &[(&[i64], i64)] = &[
        (&[], 0),
        (&[1], 1),
        (&[1, 2, 3], 6),
        (&[-5, 5], 0),
        (&[100, -40, -60], 0),
    ];
    for &(input, expected) in cases {
        assert_eq!(sum_reference(input), expected, "reference {input:?}");
        assert_eq!(sum_iter(input), expected, "iter {input:?}");
    }
}

#[test]
fn approx_eq_reports_every_mismatch() {
    let pairs = [(1.0, 1.0001, 0.001), (2.0, 2.5, 0.001), (3.0, 3.0, 0.0)];
    let failures: Vec<_> = pairs
        .iter()
        .filter_map(|&(a, b, tol)| approx_eq(a, b, tol).err())
        .collect();
    assert_eq!(failures.len(), 1);
    assert!(failures[0].contains("2.5"));
}

#[test]
fn mean_handles_empty() {
    assert_eq!(mean(&[]), None);
    assert!(approx_eq(mean(&[2.0, 4.0]).unwrap(), 3.0, 1e-9).is_ok());
}

#[cfg(feature = "extras")]
#[test]
fn feature_flag_compiles_when_enabled() {
    assert_eq!(cargo_tooling::feature_banner(), "extras enabled");
}
