/// @file
/// An LRU cache with O(1) `find` and `put`.
///
/// Two structures, one bridge:
///
/// * a `std::list<Entry>` ordered most-recent-first, giving O(1) move-to-front and O(1)
///   removal of the victim;
/// * a `std::unordered_map<Key, list::iterator>` giving O(1) lookup of an entry's *position*.
///
/// The bridge is storing `list::iterator`s in the map. That is only sound because `splice`
/// and `push_front` never invalidate iterators to other nodes -- which is exactly why the
/// recency update is a `splice` and not an erase-then-insert.
///
/// The trap this item exists to show: `find` on an LRU cache **mutates** it (it refreshes
/// recency). `find` therefore cannot be `const`, and reading without affecting eviction needs
/// a separate `peek`. If you make `find` const with a `mutable` list, every `const` member
/// function silently changes eviction order.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <functional>
#include <list>
#include <memory>
#include <string>
#include <string_view>
#include <unordered_map>
#include <utility>
#include <vector>

namespace ladder {

/// Least-recently-used cache with a fixed capacity.
template <class Key, class Value, class Hash = std::hash<Key>>
class LruCache {
    struct Entry {
        Key key;
        Value value;
    };
    using List = std::list<Entry>;
    using Index = std::unordered_map<Key, typename List::iterator, Hash>;

public:
    /// `capacity` is the maximum number of live entries; 0 stores nothing.
    explicit LruCache(std::size_t capacity) : capacity_(capacity) {}

    /// Looks up `key`. A hit refreshes recency, so this is not const.
    /// The returned pointer is valid until the entry is evicted or erased.
    const Value* find(const Key& key) {
        const auto position = index_.find(key);
        if (position == index_.end()) {
            ++misses_;
            return nullptr;
        }
        ++hits_;
        touch(position->second);
        return &position->second->value;
    }

    /// Looks up `key` *without* changing recency -- the read that does not perturb eviction.
    const Value* peek(const Key& key) const {
        const auto position = index_.find(key);
        return position == index_.end() ? nullptr : &position->second->value;
    }

    [[nodiscard]] bool contains(const Key& key) const { return index_.contains(key); }

    /// Inserts `key` or overwrites it, then marks it most-recent. Evicts the least-recent
    /// entry first when the cache is full.
    template <class V>
    void put(Key key, V&& value) {
        const auto position = index_.find(key);
        if (position != index_.end()) {
            position->second->value = std::forward<V>(value);
            touch(position->second);
            return;
        }
        if (capacity_ == 0) {
            return;  // why: a zero-capacity cache can never hold anything, not even briefly
        }
        if (entries_.size() == capacity_) {
            evict_least_recent();
        }
        entries_.push_front(Entry{std::move(key), std::forward<V>(value)});
        try {
            index_.emplace(entries_.front().key, entries_.begin());
        } catch (...) {
            // why: without this the list would hold a node the index cannot see, and every
            // later eviction would erase the wrong key.
            entries_.pop_front();
            throw;
        }
    }

    /// Removes `key`; returns whether it was there.
    bool erase(const Key& key) {
        const auto position = index_.find(key);
        if (position == index_.end()) {
            return false;
        }
        entries_.erase(position->second);
        index_.erase(position);
        return true;
    }

    [[nodiscard]] std::size_t size() const noexcept { return entries_.size(); }
    [[nodiscard]] std::size_t capacity() const noexcept { return capacity_; }
    [[nodiscard]] bool empty() const noexcept { return entries_.empty(); }

    /// The key that the next eviction would remove (empty `optional` when empty).
    [[nodiscard]] const Key* least_recent_key() const noexcept {
        return entries_.empty() ? nullptr : &entries_.back().key;
    }

    [[nodiscard]] long hits() const noexcept { return hits_; }
    [[nodiscard]] long misses() const noexcept { return misses_; }
    [[nodiscard]] long evictions() const noexcept { return evictions_; }

    /// The two structures must agree: same size, every index iterator pointing at a live node,
    /// and every node's key equal to the index key that refers to it.
    [[nodiscard]] bool invariant_holds() const {
        if (entries_.size() != index_.size()) {
            return false;
        }
        for (const auto& [key, position] : index_) {
            if (position == entries_.end() || position->key != key) {
                return false;
            }
        }
        return true;
    }

    /// Keys from most to least recently used. O(n), and it does not touch recency.
    [[nodiscard]] std::vector<Key> keys_in_order() const {
        std::vector<Key> keys;
        keys.reserve(entries_.size());
        for (const auto& entry : entries_) {
            keys.push_back(entry.key);
        }
        return keys;
    }

private:
    /// Moves `position` to the front without allocating or invalidating any other iterator.
    void touch(typename List::iterator position) {
        if (position != entries_.begin()) {
            entries_.splice(entries_.begin(), entries_, position);
        }
    }

    void evict_least_recent() {
        // why erase the index first: the victim's key is about to be destroyed with its node.
        auto victim = std::prev(entries_.end());
        index_.erase(victim->key);
        entries_.pop_back();
        ++evictions_;
    }

    std::size_t capacity_;
    List entries_;   // front = most recent, back = least recent
    Index index_;    // key -> position in entries_
    long hits_ = 0;
    long misses_ = 0;
    long evictions_ = 0;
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

using Cache = ladder::LruCache<std::string, int>;

void test_put_and_find() {
    Cache cache(2);
    cache.put("a", 1);
    cache.put("b", 2);

    const int* hit = cache.find("a");
    check(hit != nullptr, "a stored key is found");
    check_eq(*hit, 1, "and returns the stored value");
    check(cache.find("nope") == nullptr, "an absent key returns nullptr");
    check_eq(cache.size(), std::size_t{2}, "size counts live entries");
    check(cache.invariant_holds(), "list and index agree");
}

void test_eviction_drops_the_least_recent() {
    Cache cache(2);
    cache.put("a", 1);
    cache.put("b", 2);
    check(cache.keys_in_order() == std::vector<std::string>({"b", "a"}),
          "the newest key is at the front");
    check(cache.least_recent_key() != nullptr && *cache.least_recent_key() == "a",
          "the victim is the oldest key");

    cache.put("c", 3);  // full: "a" must go

    check(cache.find("a") == nullptr, "the least-recent key was evicted");
    check_eq(cache.size(), std::size_t{2}, "size stays at capacity");
    check(cache.keys_in_order() == std::vector<std::string>({"c", "b"}),
          "the survivor order is newest first");
    check_eq(cache.evictions(), 1L, "one eviction was counted");
}

void test_find_refreshes_recency() {
    Cache cache(2);
    cache.put("a", 1);
    cache.put("b", 2);

    static_cast<void>(cache.find("a"));  // "a" becomes the most recent
    check(cache.keys_in_order() == std::vector<std::string>({"a", "b"}),
          "a hit moved the key to the front");

    cache.put("c", 3);  // now "b" is the victim, not "a"

    // why this check comes first: `find` itself refreshes recency, so asserting the order
    // *after* probing with find would observe the probe's effect, not the eviction's.
    check(cache.keys_in_order() == std::vector<std::string>({"c", "a"}),
          "recency order right after the eviction");
    check(cache.find("b") == nullptr, "the *least* recent key was evicted, not the oldest key");
    check(cache.find("a") != nullptr, "the refreshed key survived");
}

void test_put_on_an_existing_key_updates_in_place() {
    Cache cache(2);
    cache.put("a", 1);
    cache.put("b", 2);

    cache.put("a", 99);  // update, not a new entry

    check_eq(cache.size(), std::size_t{2}, "updating does not grow the cache");
    check_eq(*cache.find("a"), 99, "the value was overwritten");
    check(cache.keys_in_order() == std::vector<std::string>({"a", "b"}),
          "the updated key became the most recent");
    check_eq(cache.evictions(), 0L, "nothing was evicted");
}

void test_zero_capacity_stores_nothing() {
    Cache cache(0);
    cache.put("a", 1);

    check(cache.empty(), "a zero-capacity cache is always empty");
    check(cache.find("a") == nullptr, "and never returns a hit");
    check(cache.invariant_holds(), "the two structures still agree");
    check(cache.least_recent_key() == nullptr, "there is no victim to name");
}

void test_peek_does_not_change_recency() {
    Cache cache(2);
    cache.put("a", 1);
    cache.put("b", 2);

    const int* peeked = cache.peek("a");
    check(peeked != nullptr && *peeked == 1, "peek reads the value");
    check(cache.keys_in_order() == std::vector<std::string>({"b", "a"}),
          "peek left the recency order alone");

    cache.put("c", 3);  // "a" is still the victim because peek did not refresh it
    check(cache.peek("a") == nullptr, "the unrefreshed key was evicted");
    check(cache.find("b") != nullptr, "the other key survived");
}

void test_erase_removes_from_both_structures() {
    Cache cache(3);
    cache.put("a", 1);
    cache.put("b", 2);
    cache.put("c", 3);

    check(cache.erase("b"), "erasing a present key reports true");
    check(!cache.erase("b"), "erasing it again reports false");
    check_eq(cache.size(), std::size_t{2}, "size dropped by one");
    check(cache.invariant_holds(), "the index no longer mentions the erased key");
    check(cache.keys_in_order() == std::vector<std::string>({"c", "a"}),
          "the surviving order is unchanged");
    check_eq(cache.evictions(), 0L, "an erase is not an eviction");
}

void test_move_only_values() {
    ladder::LruCache<std::string, std::unique_ptr<int>> cache(2);
    auto owned = std::make_unique<int>(42);
    const int* raw = owned.get();

    cache.put("key", std::move(owned));  // no copy of the payload is possible or needed
    check(!owned, "the payload was moved out of the argument");

    const std::unique_ptr<int>* stored = cache.find("key");
    check(stored != nullptr, "the entry exists");
    check(stored->get() == raw, "the very same object is stored -- zero copies");
    check_eq(**stored, 42, "with its value intact");

    cache.put("key", std::make_unique<int>(7));  // overwrite through move assignment
    check_eq(*cache.find("key")->get(), 7, "the payload was replaced");
    check_eq(cache.size(), std::size_t{1}, "and no second entry appeared");
}

void test_hit_and_miss_counters() {
    Cache cache(2);
    cache.put("a", 1);

    static_cast<void>(cache.find("a"));
    static_cast<void>(cache.find("a"));
    static_cast<void>(cache.find("zzz"));

    check_eq(cache.hits(), 2L, "two hits");
    check_eq(cache.misses(), 1L, "one miss");
    check_eq(cache.hits() + cache.misses(), 3L, "every find() was counted exactly once");
    check_eq(cache.peek("zzz"), nullptr, "peek does not move the counters");
    check_eq(cache.misses(), 1L, "still one miss after peek");
}

void test_invariant_survives_a_random_workload() {
    // A hand-rolled LCG keeps the workload identical on every run, so a failure is repeatable.
    std::uint32_t state = 12345;
    const auto next = [&state] {
        state = state * 1664525u + 1013904223u;
        return state >> 16;
    };

    ladder::LruCache<int, int> cache(8);
    int invariant_breaks = 0;
    int over_capacity = 0;
    long find_calls = 0;

    for (int step = 0; step < 4000; ++step) {
        const int key = static_cast<int>(next() % 16);
        switch (next() % 4) {
            case 0:
            case 1:
                cache.put(key, step);
                break;
            case 2:
                static_cast<void>(cache.find(key));
                ++find_calls;
                break;
            default:
                static_cast<void>(cache.erase(key));
                break;
        }
        if (!cache.invariant_holds()) {
            ++invariant_breaks;
        }
        if (cache.size() > cache.capacity()) {
            ++over_capacity;
        }
    }

    check_eq(invariant_breaks, 0, "list and index never disagreed");
    check_eq(over_capacity, 0, "the cache never exceeded its capacity");
    check_eq(cache.size(), cache.keys_in_order().size(), "keys_in_order is as long as size()");
    check_eq(cache.hits() + cache.misses(), find_calls, "every find() was counted");
}

int run_tests() {
    test_put_and_find();
    test_eviction_drops_the_least_recent();
    test_find_refreshes_recency();
    test_put_on_an_existing_key_updates_in_place();
    test_zero_capacity_stores_nothing();
    test_peek_does_not_change_recency();
    test_erase_removes_from_both_structures();
    test_move_only_values();
    test_hit_and_miss_counters();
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

    ladder::LruCache<std::string, int> cache(2);
    cache.put("one", 1);
    cache.put("two", 2);
    cache.put("three", 3);  // evicts "one"
    std::printf(
        "size=%zu hit(one)=%d hit(two)=%d order=%s evictions=%ld\n", cache.size(),
        cache.find("one") ? 1 : 0, cache.find("two") ? 1 : 0,
        cache.keys_in_order().front().c_str(), cache.evictions());
    return status;
}
