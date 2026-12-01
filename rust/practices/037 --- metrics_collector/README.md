# 037 · Metrics collector: counters, gauges, histograms

Telemetry over atomics: `fetch_add` on the hot path, buckets instead of samples for latency, and a registry that is
idempotent so re-registering from a request handler does not reset a counter to zero.

## Problem

- `Counter` — monotonic `u64`, `inc`/`add`/`get`, safe to share across threads.
- `Gauge` — signed `i64`, `set`/`add`/`inc`/`dec`/`get`.
- `Histogram` — fixed bounds, `observe(value)`, `snapshot()` with per-bucket counts, count, sum, mean and
  `estimate_quantile(q)`.
- `Registry` — one namespace: `counter(name)`, `gauge(name)`, `histogram(name, bounds)`, `snapshot()`.
- Registration is idempotent; a name reused as a different kind is a panic, not a silent alias.

## Interface

```rust
pub struct Counter;   // inc, add(u64), get() -> u64
pub struct Gauge;     // set, add(i64), inc, dec, get() -> i64

pub struct HistogramSnapshot {
    pub bounds: Vec<u64>, pub counts: Vec<u64>, pub count: u64, pub sum: u64,
}
impl HistogramSnapshot {
    pub fn mean(&self) -> Option<f64>;
    pub fn cumulative(&self, bucket: usize) -> u64;
    pub fn estimate_quantile(&self, q: f64) -> Option<u64>;
}

impl Histogram { pub fn new(bounds: Vec<u64>) -> Self; pub fn observe(&self, value: u64); pub fn snapshot(&self) -> HistogramSnapshot; }

impl Registry {
    pub fn counter(&self, name: &str) -> Arc<Counter>;
    pub fn gauge(&self, name: &str) -> Arc<Gauge>;
    pub fn histogram(&self, name: &str, bounds: Vec<u64>) -> Arc<Histogram>;
    pub fn snapshot(&self) -> Snapshot;   // BTreeMaps: sorted, so output is stable
}
```

## Why this design

1. **Atomics on the hot path, a lock only on registration.** `Counter::inc` is a single `fetch_add(Relaxed)`. A
   mutex here makes the measurement the bottleneck it was added to find, and it is the first thing to show up in a
   profile of a "slow" handler that got slower after instrumenting. `Registry` lookups take a read lock and only
   escalate to a write lock on a miss — double-checked locking, with a `RwLock` instead of atomics.
2. **`Relaxed` is enough, and saying so is the point.** These counters are independent; a snapshot may observe
   counter A's increment and not B's, which for telemetry is fine (it is not a ledger). `SeqCst` would put a fence
   on every request for a guarantee no dashboard consumes.
3. **Histograms are buckets, not samples.** Keeping every observation is unbounded memory; buckets are a fixed
   array of atomics. The cost is precision, so the method is named `estimate_quantile` and returns the *upper
   bound of the bucket* holding the quantile: with bounds `[10, 100]` and observations 11 and 12, p50 is reported
   as 100. Naming that honestly is worth more than the extra precision a reservoir sample would buy.
4. **The `+Inf` bucket is not optional.** Values above the last bound go into an overflow bucket, so
   `sum(counts) == count` always holds and the tail — the interesting part — stays visible. A histogram without
   overflow silently under-reports exactly the slow requests it exists to catch.
5. **Registration is idempotent, and the type is part of the name.** `counter("requests")` from every handler must
   return the same counter (resetting on re-registration is the classic "metrics always read zero" bug). Reusing a
   name as a *different* kind panics loudly, because the alternative — returning a gauge where a counter was
   expected — corrupts every dashboard downstream of it.
6. **Gauges are `i64`, counters are `u64`.** A queue depth computed as `produced - consumed` can momentarily be
   negative under a racing sampler; a counter can only wrap. Two types, and the arithmetic at the call site says
   which is intended.
7. **`bounds` are sorted and deduplicated by `new`.** An unsorted bound list silently produces a wrong cumulative
   distribution, and that is a bug that only shows up in a graph nobody can explain. Normalising once at
   construction costs nothing.

## Complexity

| operation | time | space |
|---|---|---|
| `Counter::inc` | O(1), one relaxed `fetch_add` | O(1) |
| `Gauge::add` | O(1) | O(1) |
| `Histogram::observe` | O(log b) — `partition_point` over `b` bounds | O(b) fixed |
| `snapshot()` | O(metrics + b) | O(metrics + b) |
| `Registry::counter/gauge/histogram` | O(log m) read lock, O(log m) write on a miss | O(m) |

`b` is the bucket count, `m` the number of registered metrics. A histogram never grows with traffic, which is the
whole reason to use one instead of a `Vec` of latencies.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| A `Mutex<u64>` counter | the instrumented handler is slower than the bottleneck | the design: atomics |
| `SeqCst` everywhere | a fence per increment; no consumer can tell the difference | the design: `Relaxed` |
| Storing every observation | memory grows with traffic: a `Vec<u64>` leak with a nice name | `estimate_quantile` + fixed buckets |
| No overflow bucket | `sum(counts) != count`, and the tail vanishes from every percentile | `the_overflow_bucket_keeps_the_tail_visible` |
| Presenting a bucket quantile as exact | p99 "150 ms" is really "≤ 250 ms": wrong capacity decisions | `estimate_quantile` + `a_quantile_is_an_estimate_of_its_bucket` |
| Re-registering resets the metric | every handler creates a fresh counter and the dashboard reads 0 | `registration_is_idempotent` |
| A name reused as another kind | a gauge silently shadows a counter | `a_metric_name_has_one_kind` |
| Unsorted `bounds` | a partition point that bisects the wrong way: garbage buckets | `unsorted_bounds_are_normalised` |
| `HashMap` in the snapshot | output order varies per process: unstable dashboards and diffs | `a_snapshot_is_sorted_and_complete` |
| Bucket boundaries exclusive (`< bound`) | every value lands one bucket too high | `histograms_bucket_at_the_boundaries` |

## Follow-ups

- **Exemplars / native histograms**: record a few sample values per bucket so a slow request can be shown next to
  the bucket it landed in. That is the Prometheus answer to "estimate vs exact", and it costs a bounded buffer.
- **Prometheus text exposition** on top of `Snapshot`: a `Display` impl, sorted names, `_bucket{le="..."}` lines.
  That is what makes this item real rather than an exercise.
- **Cardinality control**: label support (`http_requests{path="/users/{id}"}`) with a hard cap per metric, because
  unbounded label values are how a metrics backend falls over (item 028's bounded-memory problem, one level up).

## Drills

**D11 · Atomic orderings and metrics; S08 · snapshotting concurrent state.** Exercise: change `Counter` to a
`RwLock<u64>` and re-run `a_counter_is_exact_across_threads` — it still passes, which is the lesson: correctness
does not distinguish the designs, throughput does. Then write a `prometheus_text()` renderer from `Snapshot`, and
decide where the `+Inf` bucket has to appear so that the exposition is valid.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The C++ counterpart of this
number uses `std::atomic` with the same semantics; the Rust version adds the registry's idempotent registration and
the `estimate_quantile` naming, which are the decisions that keep the item honest. Written for this item: the
bucket arithmetic with `partition_point`, the overflow bucket, the double-checked registry, and the eleven tests
including two multi-threaded counting checks.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
