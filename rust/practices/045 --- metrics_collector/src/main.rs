//! Demo: a registry that a request handler would touch, snapshotted twice.

use metrics_collector::Registry;

fn main() {
    let registry = Registry::new();
    let requests = registry.counter("http_requests_total");
    let in_flight = registry.gauge("http_in_flight");
    let latency = registry.histogram("http_latency_ms", vec![5, 10, 25, 50, 100, 250]);

    // Three simulated requests, with the handler updating the same three metrics each time.
    for (index, ms) in [3u64, 12, 240].into_iter().enumerate() {
        in_flight.inc();
        requests.inc();
        latency.observe(ms);
        in_flight.dec();
        println!("request {} took {ms} ms", index + 1);
    }

    let snapshot = registry.snapshot();
    println!("\ncounters: {:?}", snapshot.counters);
    println!("gauges:   {:?}", snapshot.gauges);

    let latency = &snapshot.histograms["http_latency_ms"];
    println!("buckets:  {:?} -> {:?}", latency.bounds, latency.counts);
    println!(
        "count {}, sum {} ms, mean {:?}, p50 estimate {:?}, p99 estimate {:?}",
        latency.count,
        latency.sum,
        latency.mean(),
        latency.estimate_quantile(0.5),
        latency.estimate_quantile(0.99)
    );
}
