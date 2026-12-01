//! Counters, gauges and histograms over atomics, plus a registry that snapshots them by name.
//!
//! * **Atomics for the hot path, a lock only for registration.** `Counter::inc` is one `fetch_add(Relaxed)`;
//!   measuring a request must not take a mutex, or the measurement becomes the bottleneck it was added to find.
//!   The registry takes a lock only when a metric is *looked up or created*, never per observation.
//! * **`Relaxed` is the right ordering here.** These are independent counters with no read-modify-write
//!   relationship between them: a snapshot may see counter A incremented and counter B not yet, and that is
//!   acceptable for telemetry (it is not a ledger). `SeqCst` would add fences to every increment for a guarantee
//!   no dashboard can use. The one place ordering matters is *creating* a metric, and that goes through the lock.
//! * **A histogram is buckets, not samples.** Storing every observation is unbounded memory; storing buckets is a
//!   fixed array of atomics and gives an *estimate* of a quantile (the upper bound of the bucket holding it),
//!   never an exact one. The API says `estimate_quantile` for that reason: a p99 that is really "≤ 250 ms" is
//!   honest, and a p99 computed from buckets and presented as exact is a bug report waiting to happen.
//! * **The overflow bucket exists.** Values above the largest bound land in `+Inf`; without it, `count` and the
//!   bucket counts disagree and every dashboard under-reports the tail — exactly the part of the distribution
//!   that histograms are for.
//! * **Registration is idempotent.** `registry.counter("requests")` called from every request handler must return
//!   the same counter, not a fresh one: resetting on re-registration is the classic "metrics always read zero"
//!   bug in a threaded server.
//! * **Gauges are `i64`, counters are `u64`.** A gauge that can go negative must not be a counter (a queue length
//!   computed as `produced - consumed` can be negative under a racing sampler), and a counter that can wrap must
//!   be wide. Different types make the intended arithmetic obvious at the call site.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// Monotonic count. `inc` is one relaxed atomic add.
#[derive(Debug, Default)]
pub struct Counter {
    value: AtomicU64,
}

impl Counter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn inc(&self) {
        self.add(1);
    }

    pub fn add(&self, delta: u64) {
        self.value.fetch_add(delta, Ordering::Relaxed);
    }

    pub fn get(&self) -> u64 {
        self.value.load(Ordering::Relaxed)
    }
}

/// A value that goes up and down.
#[derive(Debug, Default)]
pub struct Gauge {
    value: AtomicI64,
}

impl Gauge {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&self, value: i64) {
        self.value.store(value, Ordering::Relaxed);
    }

    pub fn add(&self, delta: i64) {
        self.value.fetch_add(delta, Ordering::Relaxed);
    }

    pub fn inc(&self) {
        self.add(1);
    }

    pub fn dec(&self) {
        self.add(-1);
    }

    pub fn get(&self) -> i64 {
        self.value.load(Ordering::Relaxed)
    }
}

/// One observation of a histogram: counts per bucket plus the running total.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistogramSnapshot {
    /// Upper bounds in ascending order; the implicit `+Inf` bucket is last and has no bound.
    pub bounds: Vec<u64>,
    /// Counts per bucket: `counts[i]` for `bounds[i]`, `counts[last]` for everything above the last bound.
    pub counts: Vec<u64>,
    pub count: u64,
    pub sum: u64,
}

impl HistogramSnapshot {
    pub fn mean(&self) -> Option<f64> {
        (self.count > 0).then(|| self.sum as f64 / self.count as f64)
    }

    /// Cumulative count of observations `<= bounds[bucket]`.
    pub fn cumulative(&self, bucket: usize) -> u64 {
        self.counts[..=bucket.min(self.counts.len() - 1)]
            .iter()
            .sum()
    }

    /// Estimated quantile: the upper bound of the bucket containing the `q`-th observation.
    ///
    /// An estimate, not an exact value: with bounds `[10, 100]` and observations 11 and 12, p50 is reported as
    /// 100. Marking it `estimate_` is the cheapest way to stop that from becoming a surprise.
    pub fn estimate_quantile(&self, q: f64) -> Option<u64> {
        if self.count == 0 {
            return None;
        }
        let rank = ((q.clamp(0.0, 1.0) * self.count as f64).ceil() as u64).max(1);
        let mut seen = 0;
        for (index, count) in self.counts.iter().enumerate() {
            seen += count;
            if seen >= rank {
                return Some(*self.bounds.get(index).unwrap_or(&u64::MAX));
            }
        }
        Some(u64::MAX)
    }
}

/// Bucketed histogram over relaxed atomics.
#[derive(Debug)]
pub struct Histogram {
    bounds: Vec<u64>,
    /// `counts.len() == bounds.len() + 1`: the last slot is the `+Inf` overflow bucket.
    counts: Vec<AtomicU64>,
    sum: AtomicU64,
    count: AtomicU64,
}

impl Histogram {
    /// `bounds` are sorted and deduplicated for you: an unsorted set of bounds is a caller mistake that would
    /// otherwise silently produce a wrong cumulative distribution.
    pub fn new(mut bounds: Vec<u64>) -> Self {
        bounds.sort_unstable();
        bounds.dedup();
        Self {
            counts: (0..=bounds.len()).map(|_| AtomicU64::new(0)).collect(),
            bounds,
            sum: AtomicU64::new(0),
            count: AtomicU64::new(0),
        }
    }

    pub fn observe(&self, value: u64) {
        // `partition_point` on a sorted slice: the first index whose bound is `>= value`.
        let index = self.bounds.partition_point(|bound| *bound < value);
        self.counts[index].fetch_add(1, Ordering::Relaxed);
        self.sum.fetch_add(value, Ordering::Relaxed);
        self.count.fetch_add(1, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> HistogramSnapshot {
        HistogramSnapshot {
            bounds: self.bounds.clone(),
            counts: self
                .counts
                .iter()
                .map(|c| c.load(Ordering::Relaxed))
                .collect(),
            count: self.count.load(Ordering::Relaxed),
            sum: self.sum.load(Ordering::Relaxed),
        }
    }
}

/// One registered metric. The registry keeps one namespace so a snapshot is namespaced and sorted.
#[derive(Debug, Clone)]
enum Metric {
    Counter(Arc<Counter>),
    Gauge(Arc<Gauge>),
    Histogram(Arc<Histogram>),
}

/// Name → metric, with idempotent registration and a point-in-time snapshot.
#[derive(Debug, Default)]
pub struct Registry {
    metrics: RwLock<BTreeMap<String, Metric>>,
}

/// Everything the registry held when the snapshot was taken, sorted by name.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Snapshot {
    pub counters: BTreeMap<String, u64>,
    pub gauges: BTreeMap<String, i64>,
    pub histograms: BTreeMap<String, HistogramSnapshot>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// why: poison recovery in both directions. A panicking request handler must not disable metrics for the rest
    /// of the process, and the map cannot be left half-updated by a panic between `insert` and return.
    fn read(&self) -> RwLockReadGuard<'_, BTreeMap<String, Metric>> {
        self.metrics
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, BTreeMap<String, Metric>> {
        self.metrics
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn counter(&self, name: &str) -> Arc<Counter> {
        // Fast path: a read lock, which is what makes handler-side lookups cheap. The write lock is only needed
        // when the name is new -- the classic double-checked pattern, done with a `RwLock` instead of atomics.
        if let Some(Metric::Counter(counter)) = self.read().get(name) {
            return Arc::clone(counter);
        }
        match self
            .write()
            .entry(name.to_owned())
            .or_insert_with(|| Metric::Counter(Arc::new(Counter::new())))
        {
            Metric::Counter(counter) => Arc::clone(counter),
            other => panic!("metric {name:?} is already registered as a different kind: {other:?}"),
        }
    }

    pub fn gauge(&self, name: &str) -> Arc<Gauge> {
        if let Some(Metric::Gauge(gauge)) = self.read().get(name) {
            return Arc::clone(gauge);
        }
        match self
            .write()
            .entry(name.to_owned())
            .or_insert_with(|| Metric::Gauge(Arc::new(Gauge::new())))
        {
            Metric::Gauge(gauge) => Arc::clone(gauge),
            other => panic!("metric {name:?} is already registered as a different kind: {other:?}"),
        }
    }

    /// Registers a histogram; `bounds` only matter on first registration, and a later call with different bounds
    /// gets the original histogram back (silently — the alternative is re-bucketing a live metric).
    pub fn histogram(&self, name: &str, bounds: Vec<u64>) -> Arc<Histogram> {
        if let Some(Metric::Histogram(histogram)) = self.read().get(name) {
            return Arc::clone(histogram);
        }
        match self
            .write()
            .entry(name.to_owned())
            .or_insert_with(|| Metric::Histogram(Arc::new(Histogram::new(bounds))))
        {
            Metric::Histogram(histogram) => Arc::clone(histogram),
            other => panic!("metric {name:?} is already registered as a different kind: {other:?}"),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let metrics = self.read();
        let mut snapshot = Snapshot::default();
        for (name, metric) in metrics.iter() {
            match metric {
                Metric::Counter(counter) => {
                    snapshot.counters.insert(name.clone(), counter.get());
                }
                Metric::Gauge(gauge) => {
                    snapshot.gauges.insert(name.clone(), gauge.get());
                }
                Metric::Histogram(histogram) => {
                    snapshot
                        .histograms
                        .insert(name.clone(), histogram.snapshot());
                }
            }
        }
        snapshot
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn a_counter_is_exact_across_threads() {
        let counter = Arc::new(Counter::new());
        thread::scope(|scope| {
            for _ in 0..8 {
                let counter = Arc::clone(&counter);
                scope.spawn(move || {
                    for _ in 0..1_000 {
                        counter.inc();
                    }
                });
            }
        });
        assert_eq!(
            counter.get(),
            8_000,
            "relaxed adds still do not lose increments"
        );
    }

    #[test]
    fn a_gauge_counts_both_ways() {
        let gauge = Gauge::new();
        gauge.inc();
        gauge.inc();
        gauge.dec();
        assert_eq!(gauge.get(), 1);
        gauge.add(-5);
        assert_eq!(gauge.get(), -4, "gauges are signed on purpose");
        gauge.set(42);
        assert_eq!(gauge.get(), 42);
    }

    #[test]
    fn histograms_bucket_at_the_boundaries() {
        let histogram = Histogram::new(vec![10, 100]);
        for value in [1, 10, 11, 100, 101] {
            histogram.observe(value);
        }
        let snapshot = histogram.snapshot();
        assert_eq!(snapshot.counts, [2, 2, 1], "<= 10, (10, 100], > 100");
        assert_eq!(snapshot.count, 5);
        assert_eq!(snapshot.sum, 223);
        assert_eq!(snapshot.cumulative(0), 2);
        assert_eq!(snapshot.cumulative(1), 4);
        assert_eq!(snapshot.cumulative(2), 5);
    }

    #[test]
    fn unsorted_bounds_are_normalised() {
        let histogram = Histogram::new(vec![100, 10, 10]);
        assert_eq!(histogram.snapshot().bounds, [10, 100]);
        assert_eq!(
            histogram.snapshot().counts.len(),
            3,
            "two bounds plus the overflow bucket"
        );
    }

    #[test]
    fn the_overflow_bucket_keeps_the_tail_visible() {
        let histogram = Histogram::new(vec![10]);
        for value in [1, 500, 900] {
            histogram.observe(value);
        }
        let snapshot = histogram.snapshot();
        assert_eq!(snapshot.counts, [1, 2]);
        assert_eq!(
            snapshot.counts.iter().sum::<u64>(),
            snapshot.count,
            "bucket counts always add up to the observation count"
        );
        assert_eq!(
            snapshot.estimate_quantile(0.99),
            Some(u64::MAX),
            "the tail is +Inf"
        );
    }

    #[test]
    fn a_quantile_is_an_estimate_of_its_bucket() {
        let histogram = Histogram::new(vec![10, 100, 1_000]);
        for value in 1..=100 {
            histogram.observe(value);
        }
        let snapshot = histogram.snapshot();
        assert_eq!(snapshot.mean(), Some(50.5));
        assert_eq!(
            snapshot.estimate_quantile(0.5),
            Some(100),
            "the bucket holding the median"
        );
        assert_eq!(snapshot.estimate_quantile(0.9), Some(100));
        assert_eq!(snapshot.estimate_quantile(1.0), Some(100));
        assert_eq!(
            snapshot.estimate_quantile(0.0),
            Some(10),
            "q is clamped, not a panic"
        );
        assert_eq!(
            Histogram::new(vec![1]).snapshot().estimate_quantile(0.5),
            None
        );
    }

    #[test]
    fn concurrent_observations_are_counted_once_each() {
        let histogram = Arc::new(Histogram::new(vec![10, 50, 100]));
        thread::scope(|scope| {
            for worker in 0..4u64 {
                let histogram = Arc::clone(&histogram);
                scope.spawn(move || {
                    for value in 1..=250u64 {
                        histogram.observe(value + worker);
                    }
                });
            }
        });
        let snapshot = histogram.snapshot();
        assert_eq!(snapshot.count, 1_000);
        assert_eq!(snapshot.counts.iter().sum::<u64>(), 1_000);
        let expected_sum: u64 = (0..4)
            .flat_map(|worker| (1..=250).map(move |v| v + worker))
            .sum();
        assert_eq!(snapshot.sum, expected_sum);
    }

    #[test]
    fn registration_is_idempotent() {
        let registry = Registry::new();
        let first = registry.counter("http_requests");
        first.add(5);
        let second = registry.counter("http_requests");
        assert_eq!(second.get(), 5, "re-registering must not reset the counter");
        second.inc();
        assert_eq!(first.get(), 6, "and both handles are the same metric");
    }

    #[test]
    fn a_metric_name_has_one_kind() {
        let registry = Registry::new();
        registry.counter("things");
        let outcome = std::panic::catch_unwind(|| registry.gauge("things"));
        assert!(
            outcome.is_err(),
            "a name reused as a different kind is a bug, not a silent alias"
        );
    }

    #[test]
    fn a_snapshot_is_sorted_and_complete() {
        let registry = Registry::new();
        registry.counter("b_requests").add(2);
        registry.counter("a_retries").inc();
        registry.gauge("queue_depth").set(-1);
        registry
            .histogram("latency_ms", vec![200, 500])
            .observe(150);
        registry.histogram("latency_ms", vec![1]).observe(300); // ignored: already registered

        let snapshot = registry.snapshot();
        let counter_names: Vec<&str> = snapshot.counters.keys().map(String::as_str).collect();
        assert_eq!(
            counter_names,
            ["a_retries", "b_requests"],
            "BTreeMap gives a stable order"
        );
        assert_eq!(snapshot.counters["b_requests"], 2);
        assert_eq!(snapshot.gauges["queue_depth"], -1);

        let latency = &snapshot.histograms["latency_ms"];
        assert_eq!(
            latency.bounds,
            [200, 500],
            "the second registration did not re-bucket"
        );
        assert_eq!(latency.count, 2);
        assert_eq!(latency.counts, [1, 1, 0]);
    }

    #[test]
    fn an_empty_registry_snapshots_to_nothing() {
        let snapshot = Registry::new().snapshot();
        assert_eq!(snapshot, Snapshot::default());
    }
}
