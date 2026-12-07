use metrics_collector::Metrics;

#[test]
fn counters_accumulate() {
    let mut metrics = Metrics::new();
    metrics.incr("requests", 1);
    metrics.incr("requests", 4);
    assert_eq!(metrics.counter("requests"), 5);
    assert_eq!(metrics.counter("unknown"), 0);
}

#[test]
fn gauges_take_last_value() {
    let mut metrics = Metrics::new();
    metrics.set_gauge("temperature", 20.5);
    metrics.set_gauge("temperature", 21.0);
    assert_eq!(metrics.gauge("temperature"), Some(21.0));
    assert_eq!(metrics.gauge("missing"), None);
}

#[test]
fn histograms_summarise() {
    let mut metrics = Metrics::new();
    for v in [10.0, 20.0, 30.0, 40.0] {
        metrics.observe("latency", v);
    }
    let stats = metrics.histogram("latency").unwrap();
    assert_eq!(stats.count, 4);
    assert_eq!(stats.mean, 25.0);
    assert_eq!(stats.min, 10.0);
    assert_eq!(stats.max, 40.0);
    assert_eq!(metrics.histogram("empty"), None);
}
