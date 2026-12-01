/// @file
/// Deduplicating a stream under a memory bound, which forces a choice: forget the old keys (exact, but only
/// within a window) or risk re-emitting them (probabilistic, but constant memory). Both are here, and the
/// API says which one you got.
///
/// * **Bounded memory cannot mean "remember everything", and the two compromises are not the same.** An
///   exact deduplicator with an eviction policy has **no false positives** and a **finite memory of the
///   past**: a key evicted and seen again is reported as new. A Bloom filter has **no false negatives** and
///   **constant memory**: a key that was never seen can be reported as seen. Naming which invariant breaks
///   is the design decision; picking a data structure without naming it is how a dedupe silently starts
///   dropping distinct records.
/// * **A Bloom filter has no false negatives, ever.** Every bit set at insert time is still set at query
///   time, so a filter can only answer "definitely not" or "maybe". That asymmetry is what makes it safe as
///   a cache pre-check and unsafe as a verdict — the test that inserts 500 keys and finds all of them is
///   asserting the invariant, not the implementation.
/// * **Size comes from the target rate, not from a magic number.** `k = ceil(-ln p / ln 2)` and
///   `m = ceil(-n ln p / (ln 2)^2)`; for 1000 items at 1% that is 7 hashes over 9586 bits. Hard-coding
///   `1 << 20` bits and 3 hashes is how a filter ends up at a 12% false-positive rate and nobody knows why.
/// * **Double hashing instead of `k` independent hashes.** Kirsch–Mitzenmacher: `pos_i = (h1 + i*h2) mod m`
///   is as good as independent hashes for a filter and costs one hash computation plus one multiply per
///   probe. `h2` is forced odd so the step cycles through the whole array.
/// * **`std::hash` is implementation-defined, and a filter is a measurement.** `fnv1a` is written out so the
///   bit positions — and therefore the measured false-positive count — are identical on every platform and
///   every standard library version. A test that asserts "about 1%" on an unspecified hash is not a test.
/// * **Saturation is visible, and it is the failure mode.** A filter sized for 1000 keys that receives
///   100 000 ends up with most bits set and answers "maybe" to everything: still no false negatives, and
///   useless. `fill_ratio()` is exposed so the caller can see it coming, and the overload test measures the
///   collapse rather than describing it.
/// * **The exact deduplicator is an LRU window, and it says so.** `capacity` is the number of distinct keys
///   remembered; a repeat inside the window is a duplicate, a repeat after eviction is new. That is a
///   *different* guarantee from "seen before, ever", and a dedupe's documentation must state which one it
///   makes.

#include <bit>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <list>
#include <stdexcept>
#include <string>
#include <string_view>
#include <unordered_map>
#include <vector>

namespace ladder {

/// FNV-1a, written out: a filter's measured false-positive rate is only reproducible if its hash is.
[[nodiscard]] inline std::uint64_t fnv1a(std::string_view key) noexcept {
    std::uint64_t hash = 0xcbf29ce484222325ull;
    for (const char c : key) {
        hash ^= static_cast<unsigned char>(c);
        hash *= 0x100000001b3ull;
    }
    return hash;
}

class BloomFilter {
public:
    /// `expected_items` at `false_positive_rate`, which fixes both the bit count and the hash count.
    BloomFilter(std::size_t expected_items, double false_positive_rate) {
        if (expected_items == 0) throw std::invalid_argument("expected_items must be at least 1");
        if (!(false_positive_rate > 0.0) || !(false_positive_rate < 1.0)) {
            throw std::invalid_argument("false_positive_rate must be in (0, 1)");
        }
        constexpr double kLn2 = 0.69314718055994530942;
        const double n = static_cast<double>(expected_items);
        const double ln_p = std::log(false_positive_rate);
        hash_count_ = static_cast<std::size_t>(std::ceil(-ln_p / kLn2));
        const auto bits = static_cast<std::size_t>(std::ceil(-n * ln_p / (kLn2 * kLn2)));
        bit_count_ = ((bits + 63) / 64) * 64;  // a whole number of 64-bit words
        words_.assign(bit_count_ / 64, 0);
    }

    void add(std::string_view key) noexcept {
        const std::uint64_t first = fnv1a(key);
        const std::uint64_t step = (first >> 33) | 1ull;  // odd, so the walk covers the whole array
        for (std::size_t i = 0; i < hash_count_; ++i) {
            set_bit(static_cast<std::size_t>((first + i * step) % bit_count_));
        }
    }

    /// "Definitely not" or "maybe". There is no third answer, and no false negatives.
    [[nodiscard]] bool maybe_contains(std::string_view key) const noexcept {
        const std::uint64_t first = fnv1a(key);
        const std::uint64_t step = (first >> 33) | 1ull;
        for (std::size_t i = 0; i < hash_count_; ++i) {
            if (!test_bit(static_cast<std::size_t>((first + i * step) % bit_count_))) return false;
        }
        return true;
    }

    [[nodiscard]] std::size_t bits() const noexcept { return bit_count_; }
    [[nodiscard]] std::size_t hashes() const noexcept { return hash_count_; }
    [[nodiscard]] std::size_t words() const noexcept { return words_.size(); }

    /// The measured fraction of bits set: the number that explains a climbing false-positive rate.
    [[nodiscard]] double fill_ratio() const noexcept {
        std::size_t set = 0;
        for (const std::uint64_t word : words_) set += static_cast<std::size_t>(std::popcount(word));
        return static_cast<double>(set) / static_cast<double>(bit_count_);
    }

private:
    void set_bit(std::size_t bit) noexcept { words_[bit / 64] |= std::uint64_t{1} << (bit % 64); }
    [[nodiscard]] bool test_bit(std::size_t bit) const noexcept {
        return ((words_[bit / 64] >> (bit % 64)) & 1ull) != 0;
    }

    std::vector<std::uint64_t> words_;
    std::size_t bit_count_ = 0;
    std::size_t hash_count_ = 0;
};

/// Exact dedupe over the most recent `capacity` distinct keys: no false positives, and a memory of the past
/// that ends at the eviction boundary.
class ExactDeduplicator {
public:
    explicit ExactDeduplicator(std::size_t capacity) : capacity_(capacity) {
        if (capacity == 0) throw std::invalid_argument("capacity must be at least 1");
    }

    /// `true` when `key` is new *within the window*; `false` when it is a repeat.
    [[nodiscard]] bool admit(const std::string& key) {
        const auto found = index_.find(key);
        if (found != index_.end()) {
            order_.splice(order_.begin(), order_, found->second);  // refresh: it is recent again
            ++duplicates_;
            return false;
        }
        order_.push_front(key);
        index_.emplace(key, order_.begin());
        if (index_.size() > capacity_) {
            index_.erase(order_.back());  // the least recently admitted key is the one forgotten
            order_.pop_back();
        }
        return true;
    }

    [[nodiscard]] std::size_t duplicates() const noexcept { return duplicates_; }
    [[nodiscard]] std::size_t size() const noexcept { return index_.size(); }
    [[nodiscard]] std::size_t capacity() const noexcept { return capacity_; }

private:
    std::size_t capacity_;
    std::list<std::string> order_;
    std::unordered_map<std::string, std::list<std::string>::iterator> index_;
    std::size_t duplicates_ = 0;
};

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::BloomFilter;
using ladder::ExactDeduplicator;
using ladder::fnv1a;

int failures = 0;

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

void check_near(double actual, double expected, double tolerance, std::string_view what) {
    if (!(std::abs(actual - expected) <= tolerance)) {
        std::fprintf(stderr, "FAIL: %.*s (%.3f vs %.3f)\n", static_cast<int>(what.size()), what.data(),
                     actual, expected);
        ++failures;
    }
}

/// Deterministic keys: no `<random>`, no `time`, so every measured rate below is the same on every run.
[[nodiscard]] std::string key_of(std::string_view prefix, int index) {
    return std::string{prefix} + std::to_string(index);
}

void test_a_repeat_inside_the_window_is_a_duplicate() {
    ExactDeduplicator dedupe(3);

    check(dedupe.admit("a"), "a is new");
    check(!dedupe.admit("a"), "a again is a duplicate");
    check(dedupe.admit("b"), "b is new");
    check_eq(dedupe.duplicates(), std::size_t{1}, "one duplicate was counted");
    check_eq(dedupe.size(), std::size_t{2}, "two distinct keys are remembered");
}

void test_repeating_a_key_refreshes_it_against_eviction() {
    ExactDeduplicator dedupe(2);

    check(dedupe.admit("a"), "a is new");
    check(dedupe.admit("b"), "b is new");
    check(!dedupe.admit("a"), "a again is a duplicate, and it is now the most recent");
    check(dedupe.admit("c"), "c is new, so b is evicted");
    check(!dedupe.admit("a"), "a survived the eviction because it was refreshed");
    check_eq(dedupe.size(), std::size_t{2}, "the window still holds exactly two keys");
}

void test_a_key_evicted_and_seen_again_is_reported_as_new() {
    ExactDeduplicator dedupe(2);

    check(dedupe.admit("old"), "the first key is new");
    check(dedupe.admit("b"), "the second is new");
    check(dedupe.admit("c"), "the third evicts the first");
    // This is the trade the class makes, stated as a test: no false positives, finite memory.
    check(dedupe.admit("old"), "a key forgotten by eviction is new again");
    check_eq(dedupe.duplicates(), std::size_t{0}, "so nothing was ever misreported as a duplicate");
}

void test_the_bloom_filter_has_no_false_negatives() {
    BloomFilter filter(500, 0.01);
    for (int i = 0; i < 500; ++i) filter.add(key_of("seen-", i));

    int missed = 0;
    for (int i = 0; i < 500; ++i) {
        if (!filter.maybe_contains(key_of("seen-", i))) ++missed;
    }
    check_eq(missed, 0, "every inserted key is still reported as maybe-present");
}

void test_the_bloom_filter_size_comes_from_the_target_rate() {
    const BloomFilter filter(1000, 0.01);
    // k = ceil(-ln(0.01)/ln 2) = 7, m = ceil(-1000*ln(0.01)/ln(2)^2) = 9586, rounded up to whole words.
    check_eq(filter.hashes(), std::size_t{7}, "seven hashes for a 1% target");
    check(filter.bits() >= 9586 && filter.bits() <= 9586 + 63, "and 9586 bits, rounded to a word boundary");
    check_eq(filter.bits() % 64, std::size_t{0}, "which is a whole number of 64-bit words");
    check_eq(filter.words(), filter.bits() / 64, "and the word count agrees");
}

void test_the_measured_false_positive_rate_is_near_the_target() {
    BloomFilter filter(200, 0.01);
    for (int i = 0; i < 200; ++i) filter.add(key_of("member-", i));

    int false_positives = 0;
    constexpr int kProbes = 5000;
    for (int i = 0; i < kProbes; ++i) {
        if (filter.maybe_contains(key_of("absent-", i))) ++false_positives;
    }
    const double rate = static_cast<double>(false_positives) / static_cast<double>(kProbes);
    // The formula promises 1%; with a specified hash the measurement lands within a couple of points of
    // it, and an order-of-magnitude miss is what a hard-coded bit count would produce.
    check_near(rate, 0.01, 0.04, "the measured false-positive rate lands near the 1% target");
    check(filter.fill_ratio() > 0.0, "and the filter is not empty");
}

void test_saturation_is_visible_and_collapses_the_rate() {
    BloomFilter filter(100, 0.01);  // sized for a hundred keys
    const std::size_t bits_at_start = filter.bits();
    for (int i = 0; i < 2000; ++i) filter.add(key_of("flood-", i));  // twenty times the design load

    check_eq(filter.bits(), bits_at_start, "the memory did not grow: the filter is a fixed budget");
    check(filter.fill_ratio() > 0.2, "but the bits filled up, which is the visible symptom");

    int false_positives = 0;
    constexpr int kProbes = 1000;
    for (int i = 0; i < kProbes; ++i) {
        if (filter.maybe_contains(key_of("absent-", i))) ++false_positives;
    }
    const double rate = static_cast<double>(false_positives) / static_cast<double>(kProbes);
    check(rate > 0.10, "and the false-positive rate collapsed, as the formula says it must");
}

void test_hashing_is_deterministic_and_independent_of_the_standard_library() {
    check_eq(fnv1a(""), std::uint64_t{0xcbf29ce484222325ull}, "the FNV-1a offset basis is what the empty key hashes to");
    check_eq(fnv1a("a"), std::uint64_t{0xaf63dc4c8601ec8cull}, "and 'a' hashes to the published value");
    check(fnv1a("a") != fnv1a("b"), "two keys do not collide here");

    BloomFilter first(64, 0.01);
    BloomFilter second(64, 0.01);
    first.add("same-key");
    second.add("same-key");
    check_eq(first.fill_ratio(), second.fill_ratio(), "two filters agree on where a key lands");
    check_eq(first.maybe_contains("same-key"), true, "and both find it");
}

void test_invalid_configuration_is_rejected() {
    const auto rejects = [](std::size_t capacity, double rate) {
        try {
            (void)BloomFilter(capacity, rate);
        } catch (const std::invalid_argument&) {
            return true;
        }
        return false;
    };
    check(rejects(0, 0.01), "a filter for zero items is a configuration error");
    check(rejects(100, 0.0), "a target rate of zero is unreachable");
    check(rejects(100, 1.0), "and a rate of one would accept everything");
    check(!rejects(1, 0.5), "an ordinary configuration is accepted");

    bool threw = false;
    try {
        (void)ExactDeduplicator(0);
    } catch (const std::invalid_argument&) {
        threw = true;
    }
    check(threw, "an exact deduplicator with no capacity cannot dedupe anything");
}

int run_tests() {
    test_a_repeat_inside_the_window_is_a_duplicate();
    test_repeating_a_key_refreshes_it_against_eviction();
    test_a_key_evicted_and_seen_again_is_reported_as_new();
    test_the_bloom_filter_has_no_false_negatives();
    test_the_bloom_filter_size_comes_from_the_target_rate();
    test_the_measured_false_positive_rate_is_near_the_target();
    test_saturation_is_visible_and_collapses_the_rate();
    test_hashing_is_deterministic_and_independent_of_the_standard_library();
    test_invalid_configuration_is_rejected();
    return failures == 0 ? 0 : 1;
}

/// The demo streams a thousand keys with 300 duplicates through both designs, then measures the filter's
/// false-positive rate at three load factors -- the number that decides whether 1% is real.
void demo() {
    std::printf("-- 1000 items, 250 of them immediate repeats, exact window of 64 --\n");
    ExactDeduplicator dedupe(64);
    int distinct = 0;
    int remembered_duplicates = 0;
    for (int i = 0; i < 1000; ++i) {
        const int index = (i % 4 == 3) ? i - 1 : i;  // every fourth item repeats its predecessor
        if (dedupe.admit(key_of("item-", index))) {
            ++distinct;
        } else {
            ++remembered_duplicates;
        }
    }
    std::printf("  distinct emitted: %d, duplicates caught: %d, window size: %zu\n", distinct,
                remembered_duplicates, dedupe.size());

    std::printf("\n-- the same stream through a Bloom filter sized for 1000 at 1%% --\n");
    BloomFilter filter(1000, 0.01);
    std::printf("  %zu bits (%.1f KiB), %zu hashes\n", filter.bits(),
                static_cast<double>(filter.words() * 8) / 1024.0, filter.hashes());
    for (int i = 0; i < 1000; ++i) filter.add(key_of("item-", i));

    std::printf("  load   fill    measured false-positive rate\n");
    for (const int extra : {0, 1000, 5000, 20000}) {
        BloomFilter measured(1000, 0.01);
        for (int i = 0; i < 1000 + extra; ++i) measured.add(key_of("item-", i));
        int hits = 0;
        for (int i = 0; i < 2000; ++i) {
            if (measured.maybe_contains(key_of("absent-", i))) ++hits;
        }
        std::printf("  %5d  %5.1f%%  %5.2f%%\n", 1000 + extra, measured.fill_ratio() * 100.0,
                    static_cast<double>(hits) / 2000.0 * 100.0);
    }
}

}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run_tests();
    if (selftest) {
        std::printf("%s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
        return status;
    }
    demo();
    return status;
}
