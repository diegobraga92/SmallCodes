# 009 — TTL key-value store

## Problem

Store values that stop existing at a deadline: never return an expired value, and still reclaim
the memory of keys nobody reads again. Both halves matter — the naive "check the deadline on
read" leaks every key that is never read, and the naive "scan everything on a timer" is O(n)
per pass. And the whole thing must be testable without `sleep_for`.

## Interface

```cpp
struct SteadyClock {                       // real time, monotonic
    using TimePoint = std::chrono::steady_clock::time_point;
    using Duration  = std::chrono::steady_clock::duration;
    TimePoint now() const noexcept;
};

struct ManualClock {                       // time the test owns
    using TimePoint = std::chrono::milliseconds;
    using Duration  = std::chrono::milliseconds;
    TimePoint now() const noexcept;
    void advance(Duration) noexcept;
    TimePoint elapsed{0};
};

template <class Key, class Value, class Clock = SteadyClock, class Hash = std::hash<Key>>
class TtlStore {
    explicit TtlStore(Clock clock = Clock{});

    template <class V> void put(Key key, V&& value, Duration ttl);  // ttl <= 0 removes
    const Value* get(const Key& key);        // nullptr if absent *or expired*; reaps
    bool erase(const Key& key);
    std::size_t sweep();                     // remove everything due; returns the count

    std::size_t size() const noexcept;       // stored entries, expired-but-unreaped included
    bool contains(const Key& key) const;
    TimePoint now() const;
    std::size_t expirations() const noexcept;
    Clock& clock() noexcept;                 // so a ManualClock can be advanced
    bool invariant_holds() const;
};
```

## Why this design

**The clock is a parameter, not a call.** `SteadyClock::now()` is one small struct away from
being replaced by `ManualClock`, and the template takes it by value. Every expiry test then
advances a counter instead of sleeping: `test_expiry_is_exact_at_the_boundary` asserts that
`t = 9ms` is live and `t = 10ms` is not, for a 10ms TTL — impossible to assert reliably against
a real clock. Injecting time is the difference between "expiry is tested" and "expiry is a
`// TODO`".

**`steady_clock`, not `system_clock`.** A wall-clock adjustment (NTP step, DST) must not expire
entries early or resurrect them. Deadlines are only meaningful in monotonic time.

**A deadline index, so `sweep()` costs what expires.** `std::multimap<TimePoint, Key>` is
ordered by deadline; the sweep walks the due prefix and stops at the first entry still in the
future. Scanning the hash map instead is O(n) per sweep, whatever expired — the quadratic trap.

**Lazy expiry *and* bulk reaping, because each covers the other's blind spot.** `get` must not
return an expired value even if no sweep has run (correctness); `sweep` must eventually free
keys nobody reads (memory). `size()` deliberately counts stored-but-unreaped entries, and says
so — that number is honest rather than flattering.

**Overwrite has to retract the old deadline.** `put` on an existing key erases the row for the
old deadline before writing the new one. This is the bug the item is built around: leave the
stale row and a store written as "1ms TTL, then overwrite with 100ms TTL" expires the *fresh*
value at 1ms. `test_overwrite_replaces_the_old_deadline` fails immediately without it.

**Two keys may share a deadline, so the index is a multimap.** `forget_deadline` matches the
`(deadline, key)` pair, not just the deadline: erasing `"a"` must not remove `"b"`'s row.

**A non-positive TTL removes the key** rather than storing something unreadable. `put(k, v, 0ms)`
on an existing key is therefore a delete, which is what a caller passing an expired TTL means.

## Complexity

| operation | time | notes |
|---|---|---|
| `put` | O(1) average + O(log n) | hash insert/assign, one index insert, one retraction on overwrite |
| `get` (live) | O(1) average | |
| `get` (expired) | O(1) + O(log n + k) | removes the index row; `k` = entries sharing that deadline |
| `erase` | O(1) average + O(log n + k) | same |
| `sweep` | O(e log(n + e)) | `e` = entries due; untouched entries are never visited |

Space is O(n) for the map plus O(n) for the index; each stored entry contributes exactly one

## What breaks

* **Overwrite that keeps the old index row.** The store reports `sweep() == 1` at `t = 11ms`
  for an entry written with a 100ms TTL — the fresh value is gone, and `invariant_holds()`
  reports two rows for one key. This is the failure `test_overwrite_replaces_the_old_deadline`
  exists to catch, and it is invisible without the index comparison.
* **`forget_deadline` matching only the deadline.** Erasing `"a"` also drops `"b"`'s row when
  both share a deadline; `"b"` then never expires and `invariant_holds()` fails on the size
  mismatch. A `multimap` with an `equal_range` scan is required.
* **Sweeping by scanning the map.** Correct, and O(n) per call whatever is due; the lazily-set
  entries behind `sweep()` never shrink the cost. The index exists for this reason.
* **Erasing the index row before reading the key it is matched against** (`row->second` after
  `deadlines_.erase(row)`) — ASan: heap-use-after-free, on `std::string` keys immediately.
* **Testing expiry against a real clock.** `sleep_for(10ms)` then asserting expiry is either
  flaky (early wake-up) or slow; the boundary case (`t == deadline`) cannot be hit at all.
* **`get` returning the value before checking the deadline.** The expired entry is still in the
  map until a sweep, so a stale value is handed out — the exact bug TTLs exist to prevent, and
  `test_get_reaps_lazily` fails on the very first read.
* **Storing with `ttl <= 0`.** An entry that can never be read still occupies memory and now
  also occupies an index row: `contains()` returns true for something unusable.

## Drills

* [`S04`](../../README.md#s04--container-choice-lab) — swap the `multimap` index for a
`std::priority_queue` of deadlines and work out what breaks on overwrite and erase (this is the
classic lazy-deletion heap problem). * [`S05`](../../README.md#s05--string_view-tokenizer) —
attach a `TtlStore` to the LRU cache (`008`): which policy wins when a key is both least-recent
*and* expired? Write the invariant that settles it. * Add `touch(key, Duration)` to extend a
TTL, then verify with `ManualClock` that extending does not create a second index row.

## Provenance

Source: `refreshers/08_containers.cpp`. Ladder: `009`, tier T1, drills `S04`, `S05`.
Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).

row. The invariant test asserts that equality after every operation.
