use testing_toolkit::Stats;

#[test]
fn public_api_works_from_an_integration_test() {
    let mut stats = Stats::default();
    stats.add(4);
    stats.add(6);
    assert_eq!(stats.mean(), 5.0);
}
