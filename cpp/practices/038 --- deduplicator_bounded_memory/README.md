# 038 · Deduplicator with bounded memory

Two designs for the same impossible request — dedupe a stream without remembering everything — and the
measurement that separates them: an LRU window with no false positives and a finite memory of the past, and
a Bloom filter with no false negatives and constant memory.

## Problem

- `ExactDeduplicator(capacity).admit(key)` returns `true` for a key that is new *within the last `capacity`
  distinct keys*, `false` for a repeat, and counts the repeats. Memory is bounded by construction: the
  least recently admitted key is the one forgotten.
- `BloomFilter(expected_items, false_positive_rate)` derives its bit count and hash count from the target
  rate, `add(key)`, `maybe_contains(key)` — which answers "definitely not" or "maybe", never "yes" — and
  exposes `bits()`, `hashes()`, `fill_ratio()`.
- Both are bounded, and both break an invariant. The exact one can report an evicted key as new (no false
  positives, no infinite memory). The filter can report an unseen key as seen (no false negatives, constant
  memory). The README of a dedupe has to say which, and this one does.
- Hashing is `fnv1a` written out, so the measured false-positive rate is the same on every platform, and
  probing uses Kirsch–Mitzenmacher double hashing rather than `k` unrelated hashes.
- Configuration errors (zero expected items, a rate outside `(0, 1)`, a zero-capacity window) throw
  `std::invalid_argument`.

## Interface

```cpp
[[nodiscard]] std::uint64_t fnv1a(std::string_view key) noexcept;   // FNV-1a, specified

class BloomFilter {
public:
    BloomFilter(std::size_t expected_items, double false_positive_rate);
    void add(std::string_view key) noexcept;
    [[nodiscard]] bool maybe_contains(std::string_view key) const noexcept;
    [[nodiscard]] std::size_t bits() const noexcept;        // m = ceil(-n ln p / (ln 2)^2)
    [[nodiscard]] std::size_t hashes() const noexcept;      // k = ceil(-ln p / ln 2)
    [[nodiscard]] std::size_t words() const noexcept;
    [[nodiscard]] double fill_ratio() const noexcept;       // the visible symptom of overload
};

class ExactDeduplicator {
public:
    explicit ExactDeduplicator(std::size_t capacity);
    [[nodiscard]] bool admit(const std::string& key);       // true = new within the window
    [[nodiscard]] std::size_t duplicates() const noexcept;
    [[nodiscard]] std::size_t size() const noexcept;
    [[nodiscard]] std::size_t capacity() const noexcept;
};
```

## Why this design

1. **The two compromises are named, not averaged.** "Bounded memory" has exactly two honest denials —
   forget the past (LRU eviction) or risk a false positive (Bloom) — and they fail in opposite directions.
   A design that hides which one it chose will eventually be used as a verdict when it can only be a
   pre-check.
2. **No false negatives is the Bloom filter's whole contract.** Every bit set at insert time stays set, so
   `maybe_contains` returning `false` is proof of absence. That is what makes it safe in front of a cache or
   a database lookup, where a "maybe" costs one round trip and a wrong "no" costs a lost record.
3. **`k` and `m` come from the target rate.** `k = ceil(-ln p / ln 2)` and `m = ceil(-n ln p / (ln 2)^2)`
   are three lines of arithmetic that turn "1% please" into "7 hashes over 9586 bits", and the test asserts
   both numbers. Hard-coded constants are how a filter ends up at 12% while the configuration says 1%.
4. **Double hashing is an approximation, and a good one.** `(h1 + i*h2) mod m` costs one hash plus one
   multiply per probe and behaves like independent hashes for this purpose; `h2` is forced odd so the walk
   visits the whole array. The alternative — `k` separate string hashes — is `k` times the work for no
   measurable gain.
5. **A specified hash makes the measurement reproducible.** `std::hash<std::string_view>` is
   implementation-defined, so a test asserting "about 1% false positives" would be asserting a property of
   the standard library. `fnv1a` is pinned by published values (`fnv1a("a") == 0xaf63dc4c8601ec8c`) and the
   observed rate is then the same number on every run — 1.10% at design load here.
6. **Saturation is exposed rather than discovered.** `fill_ratio()` is the number that explains a climbing
   false-positive rate: 51% at design load, 98% at six times the load, and the measured rate goes 1.1% →
   9.4% → 85% → 100%. A filter is a fixed budget, and being able to *see* the budget run out is the
   difference between a capacity plan and an incident.
7. **The LRU window refreshes on a hit.** A key seen again is moved to the front, so "capacity" means "the
   most recent distinct keys" rather than "the first ones". Without the refresh, a hot key seen once at the
   start is evicted while a cold key admitted later survives — and the dedupe reports the hot key as new
   every time it cycles.
8. **The eviction boundary is a test, not a footnote.** `test_a_key_evicted_and_seen_again_is_reported_as_new`
   asserts the limitation on purpose: the window is a *cache of the recent past*, and calling it "dedupe"
   without that sentence is the misdocumentation this item exists to prevent.

## Complexity

| operation | `ExactDeduplicator` | `BloomFilter` |
|---|---|---|
| insert / probe | O(1) expected: one hash, one map lookup, one list splice | O(k): `k` multiplications and bit tests, no allocation |
| memory | O(capacity) strings — the window | O(m) bits, fixed at construction, independent of traffic |
| eviction | O(1): the tail of the list | none: bits are never cleared |
| false positives | none, ever | ~`p`, and worse as the filter saturates |
| false negatives | a key outside the window is "new" | none, ever |

At the design load the demo shows 9600 bits — 1.2 KiB — for 1000 items at a 1% target, against 64 strings for
the window. The two columns are not better or worse; they are different promises at the same memory bound.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Treating a Bloom "maybe" as "seen" | distinct records are silently dropped, and the loss is proportional to the false-positive rate | `test_the_measured_false_positive_rate_is_near_the_target` (the rate is measured, not assumed) |
| Assuming an LRU window remembers everything | a key evicted and seen again is emitted twice | `test_a_key_evicted_and_seen_again_is_reported_as_new` |
| No refresh on a hit | a hot key cycles through the window and is reported new every pass | `test_repeating_a_key_refreshes_it_against_eviction` |
| A hard-coded bit count and hash count | the realised rate is 12% against a configured 1%, and nothing says so | `test_the_bloom_filter_size_comes_from_the_target_rate` (7 hashes, 9586→9600 bits) |
| `std::hash` inside the filter | the measured rate changes with the standard library, so the test asserts nothing | `test_hashing_is_deterministic_and_independent_of_the_standard_library` (FNV-1a pinned values) |
| Filtering past the design load | the filter fills, answers "maybe" to everything, and silently stops deduping | `test_saturation_is_visible_and_collapses_the_rate` (fill 20%+, rate 10%+, memory unchanged) |
| An even hash step | `(h1 + 2i) mod 2^k` visits half the array at most, doubling the effective false-positive rate | covered by the sizing test: the step is `(h1 >> 33) | 1` |
| Zero expected items or a rate of 0 or 1 | an infinite bit count, or a filter that accepts everything | `test_invalid_configuration_is_rejected` |

## Drills

**P05 · Property-based tests and a fuzzer.** The invariants are ready-made for the drill: "no false negatives"
is a property over any sequence of inserts and probes, and "memory is constant" is a property over any load.
Exercise: generate keys randomly (seeded), insert them, and assert `maybe_contains` for every one — then do
the same through `ExactDeduplicator` and assert the *different* property it has (a repeat inside the window is
always caught). Also worth instrumenting: log `fill_ratio()` every 100 inserts and confirm the curve the
formula predicts, which is the cheapest way to see why 1% becomes 85% at six times the design load.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The Bloom-filter sizing
formulas, FNV-1a and Kirsch–Mitzenmacher double hashing are textbook; what is specific to this item is that
every claim about the two designs is measured — the false-positive rate, the bit count, the fill ratio, the
published hash values — and that the two limitations (eviction, false positives) are each pinned by a test
that asserts them as intended behaviour rather than tolerating them.

Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).
