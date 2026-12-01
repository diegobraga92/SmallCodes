# 041 · Metrics collector

A registry of counters and gauges where the *numbers* are relaxed atomics and the *lock* only guards name
lookup. Eight threads, ten thousand increments each, one shared counter, no lost update; a reference handed
out by the registry stays valid forever; and `counter("x")` after `gauge("x")` is an error rather than a
silent clash.

## Problem

- `Metrics::counter(name)` and `Metrics::gauge(name)` resolve a metric by name, creating it on first use.
  They return a reference, and that reference stays valid for the registry's lifetime — including while other
  threads register new names.
- `Counter::add(delta)` is monotonic by contract. `Gauge::set(value)` replaces, `Gauge::add(delta)` moves it
  either way. Both are single atomic operations with `memory_order_relaxed`.
- `snapshot()` returns a `std::vector<Sample>` — name, kind, value — sorted by name, copied out under a shared
  lock so the caller can serialise without holding anything.
- Registering the same name twice is idempotent; registering the same name as the other kind throws
  `std::invalid_argument`, as does an empty name.
- `Metrics` is non-copyable (it owns atomic state other threads hold references into) and movable.

## Interface

```cpp
enum class MetricKind { counter, gauge };
[[nodiscard]] constexpr std::string_view to_string(MetricKind) noexcept;

class Counter {
public:
    void add(std::int64_t delta = 1) noexcept;      // relaxed fetch_add
    [[nodiscard]] std::int64_t value() const noexcept;
};

class Gauge {
public:
    void set(std::int64_t value) noexcept;
    void add(std::int64_t delta) noexcept;
    [[nodiscard]] std::int64_t value() const noexcept;
};

struct Sample {
    std::string name;
    MetricKind kind;
    std::int64_t value;
};

class Metrics {
public:
    [[nodiscard]] Counter& counter(std::string_view name);
    [[nodiscard]] Gauge& gauge(std::string_view name);
    [[nodiscard]] std::vector<Sample> snapshot() const;   // sorted by name, detached
    [[nodiscard]] std::size_t size() const;
};
```

## Why this design

1. **The lock protects the map, not the numbers.** Resolving a name is O(log n) under a lock; `add()` is one
   atomic and takes no lock at all. Callers are expected to resolve once and keep the reference, and the test
   that does exactly that is the one measuring the property that matters — eight threads, 80 000 increments,
   no loss.
2. **`std::shared_mutex` for a scrape-heavy workload.** Registrations are rare and exclusive; `snapshot()` and
   `size()` are shared. That asymmetry is the reason to reach for a reader-writer lock rather than a plain
   `std::mutex` — and the reason the writer path still has to be correct, which the eight-thread registration
   test checks.
3. **`std::map` plus `unique_ptr` gives stable addresses.** `snapshot()` may be called, new metrics may appear,
   and a caller's `Counter&` must not move. A `std::unordered_map<std::string, Counter>` would rehash and
   dangle every reference it ever handed out — the exact bug the reference test exists to catch.
4. **Relaxed ordering, and the comment saying why.** A metric is a number to read, not a synchronisation point:
   no thread uses `requests_total` to publish data. `seq_cst` would buy ordering nobody asked for at the cost of
   a fence per increment, and claiming "we used atomics so it is thread-safe" without knowing which ordering is
   how a counter ends up both correct and mysteriously slow.
5. **`memory_order_relaxed` is still atomic, so nothing is lost.** The lost-update bug is `value_ += 1` from
   eight threads; the fix is one `fetch_add`, not a mutex. The test asserts the arithmetic total exactly
   (80 000), because "no lost updates" is a number, not a feeling.
6. **Counter versus gauge is a semantic decision, not a style one.** A counter only goes up, so `rate()` and
   `increase()` are meaningful; a gauge can go down, so it is the right home for queue depth and in-flight
   requests. Putting a gauge behind a `counter()` API (or vice versa) destroys exactly the property the
   consumer's query language assumes.
7. **A name clash is an error.** If `counter("requests")` and `gauge("requests")` both succeed, a dashboard
   summing by name will one day add a monotonically increasing total to an instantaneous level. Throwing at
   registration is the only point where the mistake is still cheap to fix.
8. **`snapshot()` copies under the lock and sorts outside it.** Every metric is read while the shared lock is
   held (so a scrape sees a consistent set of names), and the copy is sorted after the lock is released, so the
   registry is not blocked by a `n log n` sort of somebody else's data.

## Complexity

| operation | cost |
|---|---|
| `counter` / `gauge` (resolve) | O(log n) under a lock: one map lookup, plus one `unique_ptr` allocation on first use |
| `Counter::add` / `Gauge::set` | O(1), one relaxed atomic, no lock, no allocation |
| `snapshot` | O(n) reads under a shared lock, then O(n log n) to sort the copy |
| `size` | O(1) under a shared lock |
| memory | one map node + one `unique_ptr` + one atomic per metric; the two atomics per entry cost 16 bytes even though one kind is used |

That last row is the honest cost of the simple design: an `Entry` with both a `Counter` and a `Gauge` wastes
one atomic per metric. A variant-based entry would halve it, at the price of a `std::variant` visit per value
read — the wrong trade at a few hundred metrics, the right one at a few million.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `value_ += 1` from several threads | increments vanish under contention; the total is short by a variable amount | `test_eight_threads_share_one_counter_without_losing_an_increment` (exactly 80 000) |
| `unordered_map` of counters by value | a reference held across a registration dangles after a rehash | `test_references_stay_valid_when_other_metrics_are_registered` (100 registrations, then use the old reference) |
| Registering inside the hot loop | the registry lock is taken once per increment, and throughput collapses under contention | the design note on `counter()`, and the thread test resolving once per worker |
| Two kinds under one name | a dashboard sums a counter with a gauge and reports a number with no meaning | `test_registration_is_idempotent_and_kind_clashes_are_refused` |
| Registering on every request | the metric count grows without bound (`late_total_0`, `late_total_1`, …) | `test_registration_is_idempotent_…` (size stays 1) and the 101-metric test |
| Serialising while holding the lock | one slow scrape stalls every increment in the process | `snapshot()` copies under the lock and sorts after it |
| An unsorted snapshot | two scrapes cannot be diffed, and a golden file churns on every run | `test_a_snapshot_is_sorted_and_detached` |
| Treating the snapshot as live | a metric read twice in one report disagrees with itself | same test: later writes do not change the copy |

## Drills

**D14 · Cache, false sharing, branches.** Eight threads incrementing *one* `std::atomic<std::int64_t>` is the
textbook false-sharing shape: the cache line bounces between cores, and the counter's throughput is bounded by
that, not by the arithmetic. Exercise: give each thread its own `Counter` (`worker_total_N`) and sum them in
`snapshot()` — then explain why that is faster and why it changes the semantics (a scrape now sums N values
instead of reading one). Also try `memory_order_seq_cst` and measure: correct in both cases, slower in one.

**X08 · Thread testing.** The tests join before asserting, use no `sleep`, and have exact expectations: 80 000
increments for eight threads, and one counter per worker with exactly 10 000 each. Exercise: run the suite
under `-fsanitize=thread` (see item 037 for the build) and confirm the registry lock and the relaxed atomics
are both TSan-clean — a `seq_cst` counter would hide a real race elsewhere, so verify the race detector is
quiet *because* the code is right, not because the ordering is strong.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The design is the shape any
Prometheus-style registry converges on (name → typed handle, atomics behind stable handles, scrape-time copy);
what is specific to this item is that each of those decisions has a test or a measurement attached, and that the
deliberate cost — one wasted atomic per entry in exchange for a `std::variant`-free read path — is written down
rather than discovered.

Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).
