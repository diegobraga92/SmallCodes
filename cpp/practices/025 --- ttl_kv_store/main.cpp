/// @file
/// A key-value store where every entry expires at a deadline.
///
/// Three decisions carry the item:
///
/// * **The clock is injected, not called.** `TtlStore` takes a `Clock` by value and asks it
///   `now()`. Tests supply a `ManualClock` and advance it, so expiry is verified to the
///   millisecond without a single `sleep_for`. A store that called `steady_clock::now()`
///   directly could only be tested by waiting -- which is why so much expiry logic in the wild
///   is untested.
/// * **A deadline index, so sweeping is proportional to what expires.** Scanning every entry to
///   find the expired ones is O(n) *per sweep*, i.e. O(n^2) over a run. A
///   `std::multimap<TimePoint, Key>` ordered by deadline lets `sweep()` walk only the due
///   prefix and stop at the first deadline still in the future.
/// * **Expiry is lazy *and* explicit.** `get` removes an entry it finds expired (so a stale
///   value is never returned), and `sweep()` reaps in bulk (so memory is reclaimed even for
///   keys nobody reads again). Between the two, the store neither returns stale data nor grows
///   without bound.
///
/// The index is the hard part: it must be updated on insert, on overwrite (the old deadline is
/// stale and must go), on erase, and on expiry. `invariant_holds()` checks all four paths.

#include <chrono>
#include <cstddef>
#include <cstdio>
#include <functional>
#include <map>
#include <memory>
#include <string>
#include <string_view>
#include <unordered_map>
#include <utility>

namespace ladder {

/// Real time, monotonic. `steady_clock` rather than `system_clock`: a wall-clock adjustment
/// must not expire entries early or resurrect them.
struct SteadyClock {
    using TimePoint = std::chrono::steady_clock::time_point;
    using Duration = std::chrono::steady_clock::duration;

    [[nodiscard]] TimePoint now() const noexcept { return std::chrono::steady_clock::now(); }
};

/// A clock the test drives by hand. Its "time" is a duration since an arbitrary origin.
struct ManualClock {
    using TimePoint = std::chrono::milliseconds;
    using Duration = std::chrono::milliseconds;

    [[nodiscard]] TimePoint now() const noexcept { return elapsed; }
    void advance(Duration delta) noexcept { elapsed += delta; }

    TimePoint elapsed{0};
};

/// Key-value store with per-entry deadlines.
template <class Key, class Value, class Clock = SteadyClock, class Hash = std::hash<Key>>
class TtlStore {
public:
    using TimePoint = typename Clock::TimePoint;
    using Duration = typename Clock::Duration;

    explicit TtlStore(Clock clock = Clock{}) : clock_(std::move(clock)) {}

    /// Stores `value` under `key`, valid for `ttl` from now.
    ///
    /// A non-positive `ttl` means "already expired", so the key is removed instead: storing a
    /// value that can never be read is only a way to leak memory until the next sweep.
    template <class V>
    void put(Key key, V&& value, Duration ttl) {
        if (ttl <= Duration::zero()) {
            erase(key);
            return;
        }
        const TimePoint deadline = clock_.now() + ttl;

        const auto position = entries_.find(key);
        if (position != entries_.end()) {
            // why: the old deadline still sits in the index. Leave it there and a later sweep
            // expires the *fresh* value, so an overwrite would silently shorten a longer TTL.
            forget_deadline(position->first, position->second.deadline);
            position->second.value = std::forward<V>(value);
            position->second.deadline = deadline;
        } else {
            entries_.emplace(key, Entry{std::forward<V>(value), deadline});
        }

        try {
            deadlines_.emplace(deadline, key);
        } catch (...) {
            // why: an entry with no index row is invisible to sweep(), so it would outlive its
            // own deadline; drop it rather than accept a half-inserted key.
            entries_.erase(key);
            throw;
        }
    }

    /// Returns the stored value, or nullptr when the key is absent **or already expired**.
    /// An expired entry found here is removed from both structures.
    const Value* get(const Key& key) {
        const auto position = entries_.find(key);
        if (position == entries_.end()) {
            return nullptr;
        }
        if (position->second.deadline <= clock_.now()) {
            // Lazy expiry: the value must not be handed out even though the sweep has not run.
            const TimePoint deadline = position->second.deadline;
            forget_deadline(position->first, deadline);
            entries_.erase(position);
            ++expirations_;
            return nullptr;
        }
        return &position->second.value;
    }

    /// Removes `key` whether or not it has expired; false when it was not stored.
    bool erase(const Key& key) {
        const auto position = entries_.find(key);
        if (position == entries_.end()) {
            return false;
        }
        forget_deadline(position->first, position->second.deadline);
        entries_.erase(position);
        return true;
    }

    /// Removes every entry whose deadline has passed; returns how many.
    std::size_t sweep() {
        const TimePoint now = clock_.now();
        std::size_t removed = 0;
        auto row = deadlines_.begin();
        // The index is ordered by deadline, so the walk stops at the first entry still live.
        while (row != deadlines_.end() && row->first <= now) {
            const auto position = entries_.find(row->second);
            // why the deadline comparison: the key may have been overwritten since this row was
            // written, and its current deadline is the one that counts.
            if (position != entries_.end() && position->second.deadline == row->first) {
                entries_.erase(position);
                ++removed;
            }
            row = deadlines_.erase(row);
        }
        expirations_ += removed;
        return removed;
    }

    /// Number of stored entries, including expired ones not yet reaped. Call `sweep()` first if
    /// you need the live count.
    [[nodiscard]] std::size_t size() const noexcept { return entries_.size(); }
    [[nodiscard]] bool contains(const Key& key) const {
        return entries_.find(key) != entries_.end();
    }
    [[nodiscard]] TimePoint now() const { return clock_.now(); }

    /// Entries removed because of their deadline (lazily or by `sweep`).
    [[nodiscard]] std::size_t expirations() const noexcept { return expirations_; }

    /// The clock, by reference: a `ManualClock` has to be advanced from outside.
    [[nodiscard]] Clock& clock() noexcept { return clock_; }

    /// Both structures must describe the same set of keys, with matching deadlines.
    [[nodiscard]] bool invariant_holds() const {
        if (entries_.size() != deadlines_.size()) {
            return false;
        }
        for (const auto& [key, entry] : entries_) {
            std::size_t matches = 0;
            const auto range = deadlines_.equal_range(entry.deadline);
            for (auto row = range.first; row != range.second; ++row) {
                if (row->second == key) {
                    ++matches;
                }
            }
            if (matches != 1) {
                return false;
            }
        }
        return true;
    }

private:
    struct Entry {
        Value value;
        TimePoint deadline;
    };

    using Index = std::unordered_map<Key, Entry, Hash>;
    using DeadlineRows = std::multimap<TimePoint, Key>;

    /// Drops the index row for exactly one `(deadline, key)` pair.
    void forget_deadline(const Key& key, TimePoint deadline) {
        const auto range = deadlines_.equal_range(deadline);
        for (auto row = range.first; row != range.second; ++row) {
            if (row->second == key) {
                deadlines_.erase(row);
                return;
            }
        }
    }

    Clock clock_;
    Index entries_;
    DeadlineRows deadlines_;
    std::size_t expirations_ = 0;
};

}  // namespace ladder

namespace {

int failures = 0;

/// Records a failed expectation without aborting the whole suite.
void check(bool ok, std::string_view what) {
    if (!ok) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

template <class A, class B>
void check_eq(const A& actual, const B& expected, std::string_view what) {
    if (!(actual == expected)) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

using Store = ladder::TtlStore<std::string, int, ladder::ManualClock>;
using std::chrono::milliseconds;

void test_put_and_get_before_the_deadline() {
    Store store;
    store.put("a", 1, milliseconds{10});

    const int* found = store.get("a");
    check(found != nullptr, "a store at t=0 is readable at t=0");
    check_eq(*found, 1, "with the stored value");
    check(store.get("absent") == nullptr, "an absent key returns nullptr");
    check_eq(store.size(), std::size_t{1}, "one entry");
    check(store.invariant_holds(), "index and deadlines agree");
}

void test_expiry_is_exact_at_the_boundary() {
    Store store;
    store.put("a", 1, milliseconds{10});  // deadline 10

    store.clock().advance(milliseconds{9});
    check(store.get("a") != nullptr, "t=9 is still inside a 10ms ttl");

    store.clock().advance(milliseconds{1});  // t=10 == deadline
    check(store.get("a") == nullptr, "the deadline itself is already expired (t >= deadline)");
    check_eq(store.size(), std::size_t{0}, "the expired entry was reaped by get()");
}

void test_get_reaps_lazily() {
    Store store;
    store.put("a", 1, milliseconds{10});
    store.put("b", 2, milliseconds{20});
    store.clock().advance(milliseconds{10});  // "a" is due, "b" is not

    check_eq(store.size(), std::size_t{2}, "nothing has been swept yet: size still counts both");
    check(store.get("a") == nullptr, "the expired value is never handed out");
    check_eq(store.size(), std::size_t{1}, "and get() removed it");
    check(store.invariant_holds(), "both structures dropped it");
    check_eq(store.expirations(), std::size_t{1}, "the expiry was counted");
    check(store.get("b") != nullptr, "the live entry is untouched");
}

void test_sweep_removes_only_the_due_entries() {
    Store store;
    store.put("a", 1, milliseconds{5});
    store.put("b", 2, milliseconds{10});
    store.put("c", 3, milliseconds{20});

    store.clock().advance(milliseconds{10});
    check_eq(store.sweep(), std::size_t{2}, "two entries were due");
    check_eq(store.size(), std::size_t{1}, "one entry remains");
    check(store.contains("c"), "the far-future entry survived");
    check(store.invariant_holds(), "the index was trimmed with the map");

    check_eq(store.sweep(), std::size_t{0}, "a second sweep finds nothing to do");
    store.clock().advance(milliseconds{10});
    check_eq(store.sweep(), std::size_t{1}, "the last entry expires on its own deadline");
    check(store.invariant_holds(), "and the store is empty and consistent");
}

void test_overwrite_replaces_the_old_deadline() {
    Store store;
    store.put("k", 1, milliseconds{10});   // deadline 10
    store.clock().advance(milliseconds{5});
    store.put("k", 2, milliseconds{100});  // deadline 105, the row for 10 must be gone

    store.clock().advance(milliseconds{6});  // t=11, past the *old* deadline
    // why this is the assertion that matters: with a stale index row, this sweep would kill
    // the entry that was just written with a 100ms ttl.
    check_eq(store.sweep(), std::size_t{0}, "the stale deadline must not expire the fresh value");
    const int* found = store.get("k");
    check(found != nullptr && *found == 2, "the fresh value is still live at t=11");
    check(store.invariant_holds(), "exactly one index row survives");

    store.clock().advance(milliseconds{94});  // t=105
    check(store.get("k") == nullptr, "the new deadline expires it, not the old one");
}

void test_non_positive_ttl_stores_nothing() {
    Store store;
    store.put("a", 1, milliseconds{-5});
    check(!store.contains("a"), "a negative ttl never stores anything");

    store.put("b", 2, milliseconds{10});
    store.put("b", 3, milliseconds{0});  // an overwrite with ttl 0 removes the entry
    check(!store.contains("b"), "a zero ttl removes an existing key");
    check_eq(store.size(), std::size_t{0}, "nothing was left behind");
    check(store.invariant_holds(), "and no orphan index row was left either");
}

void test_two_keys_with_the_same_deadline() {
    Store store;
    store.put("a", 1, milliseconds{10});
    store.put("b", 2, milliseconds{10});  // the same deadline: two rows in the multimap

    check(store.erase("a"), "erase removes one of the two");
    check(store.invariant_holds(), "and only its own index row");
    check(store.contains("b"), "the twin with the same deadline is untouched");

    store.clock().advance(milliseconds{10});
    check_eq(store.sweep(), std::size_t{1}, "exactly one entry was due");
    check(!store.contains("a") && !store.contains("b"), "both are gone now");
    check(store.invariant_holds(), "the store is consistent and empty");
}

void test_move_only_payloads() {
    ladder::TtlStore<std::string, std::unique_ptr<int>, ladder::ManualClock> store;
    auto owned = std::make_unique<int>(42);
    const int* raw = owned.get();

    store.put("k", std::move(owned), milliseconds{100});
    check(!owned, "the payload was moved into the store");

    const std::unique_ptr<int>* stored = store.get("k");
    check(stored != nullptr && stored->get() == raw, "the same object came back, uncopied");
    check_eq(**stored, 42, "with its value intact");
    check(store.invariant_holds(), "the index agrees");
}

void test_the_real_clock_is_usable_without_sleeping() {
    ladder::TtlStore<std::string, int> store;  // SteadyClock

    store.put("short", 1, std::chrono::seconds{-1});  // already expired
    store.put("long", 2, std::chrono::hours{1});

    check(store.get("short") == nullptr, "a negative ttl is expired before it is even stored");
    const int* found = store.get("long");
    check(found != nullptr && *found == 2, "a one-hour ttl is live -- and no sleep was needed");
    check(store.invariant_holds(), "the real clock path keeps the same invariants");
}

void test_invariant_survives_a_random_workload() {
    // A hand-rolled LCG keeps the workload identical on every run, so a failure is repeatable.
    std::uint32_t state = 99991;
    const auto next = [&state] {
        state = state * 1664525u + 1013904223u;
        return state >> 16;
    };

    Store store;
    int invariant_breaks = 0;
    std::size_t expirations_seen = 0;

    for (int step = 0; step < 3000; ++step) {
        const std::string key = std::string(1, static_cast<char>('a' + next() % 8));
        switch (next() % 5) {
            case 0:
            case 1:
                store.put(key, step, milliseconds{static_cast<long>(next() % 50)});
                break;
            case 2:
                static_cast<void>(store.get(key));
                break;
            case 3:
                static_cast<void>(store.erase(key));
                break;
            default:
                store.clock().advance(milliseconds{static_cast<long>(next() % 10)});
                static_cast<void>(store.sweep());
                break;
        }
        if (!store.invariant_holds()) {
            ++invariant_breaks;
        }
        if (store.expirations() < expirations_seen) {
            ++invariant_breaks;  // the counter must never go backwards
        }
        expirations_seen = store.expirations();
    }

    check_eq(invariant_breaks, 0, "the deadline index never drifted from the map");
}

int run_tests() {
    test_put_and_get_before_the_deadline();
    test_expiry_is_exact_at_the_boundary();
    test_get_reaps_lazily();
    test_sweep_removes_only_the_due_entries();
    test_overwrite_replaces_the_old_deadline();
    test_non_positive_ttl_stores_nothing();
    test_two_keys_with_the_same_deadline();
    test_move_only_payloads();
    test_the_real_clock_is_usable_without_sleeping();
    test_invariant_survives_a_random_workload();
    return failures == 0 ? 0 : 1;
}

}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run_tests();

    if (selftest) {
        std::printf("%s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
        return status;
    }

    ladder::TtlStore<std::string, int> store;  // the real clock
    store.put("session", 42, std::chrono::seconds{1});
    store.put("stale", 7, std::chrono::seconds{-1});
    const int* live = store.get("session");
    std::printf(
        "live=%d stale_present=%d size=%zu\n", live != nullptr ? *live : -1,
        store.get("stale") != nullptr ? 1 : 0, store.size());
    return status;
}
