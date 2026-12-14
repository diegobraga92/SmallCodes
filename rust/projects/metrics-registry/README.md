# metrics-registry

An in-process metrics registry with counters, gauges and histograms. Counters
only increase, gauges hold a current value, and histogram samples reduce to
count, mean, min and max.

## Run

```sh
cd rust/projects/metrics-registry
cargo test --offline
```

Follow-up ideas: labels, Prometheus exposition, rolling windows and lock-free
hot paths.
