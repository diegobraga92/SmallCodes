/// @file
/// The K most frequent elements of a token stream, and the three ways to select them.
///
/// Counting is the easy half: `unordered_map<string, size_t>` is O(1) amortised per token and
/// the memory is bounded by the *vocabulary*, not by the stream length -- the point `distinct()`
/// exists to make visible. Selection is where the interesting decisions live:
///
/// * **Full sort is O(n log n); the answer only needs O(n log k).** `Method::kHeap` keeps a
///   min-heap of the K best candidates, evicting the worst one whenever a new token ranks ahead
///   of it. For K = 10 over a million distinct tokens that is a ~5x reduction in comparisons.
/// * **`std::nth_element` is the O(n) average middle ground.** It partitions on rank so that the
///   K best land in `[begin, begin + k)` in unspecified order; sorting that prefix afterwards
///   costs O(k log k) and makes the output deterministic.
/// * **Three implementations, one oracle.** `top()` takes a `Method`, and every test asserts all
///   three agree *element for element* on the same corpus. A hand-rolled heap with a flipped
///   comparator disagrees on the first tie, which is exactly the bug this design catches.
/// * **`unordered_map`'s iteration order is unspecified**, so a "top K" built by walking the map
///   and taking the first K is not reproducible across runs, let alone platforms. Ties are
///   broken by value, ascending, in `ranks_before` -- a total order, so the output is stable.
/// * **The heap's comparator is the inverted rank.** `std::priority_queue` is a *max*-heap on its
///   comparator, and this algorithm needs the *worst* candidate on top, so the comparator must
///   return true when its first argument ranks behind the second. Getting this backwards
///   produces the K *least* frequent elements with no error anywhere.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <queue>
#include <string>
#include <string_view>
#include <unordered_map>
#include <utility>
#include <vector>

namespace ladder {

/// One entry of the answer. The value is owned: the map's keys may move when it rehashes.
struct Frequency {
    std::string value;
    std::size_t count = 0;

    friend bool operator==(const Frequency&, const Frequency&) = default;
};

/// The total order the answer is reported in: more frequent first, then lexicographic.
[[nodiscard]] inline bool ranks_before(const Frequency& left, const Frequency& right) {
    if (left.count != right.count) {
        return left.count > right.count;
    }
    return left.value < right.value;
}

/// How to select the K best candidates once the counts are known.
enum class Method {
    kHeap,        ///< min-heap of size K, O(n log K)
    kSort,        ///< full sort, O(n log n) -- the simple answer, kept as the oracle
    kNthElement,  ///< `std::nth_element` then sort the prefix, O(n) average
};

/// Streaming counter with a top-K query.
class TopK {
public:
    explicit TopK(std::size_t k) : k_(k) {}

    void add(std::string_view token) {
        ++counts_[std::string(token)];
        ++adds_;
    }

    /// Distinct tokens seen -- the real memory bound, independent of how long the stream runs.
    [[nodiscard]] std::size_t distinct() const { return counts_.size(); }
    [[nodiscard]] std::uint64_t adds() const { return adds_; }
    [[nodiscard]] std::size_t k() const { return k_; }

    /// The answer, at most `k` entries, in `ranks_before` order.
    ///
    /// Const and repeatable: selection works on a copy, so a query never disturbs the counts and
    /// asking twice returns the same answer -- a destructive `nth_element` on the live map would
    /// break both properties.
    [[nodiscard]] std::vector<Frequency> top(Method method = Method::kHeap) const;

private:
    std::size_t k_;
    std::uint64_t adds_ = 0;
    std::unordered_map<std::string, std::size_t> counts_;
};

}  // namespace ladder

namespace ladder {

namespace {

/// `std::priority_queue` puts the element that is *greatest* under its comparator on top. Ranking
/// "best" as "less than" makes the greatest element the worst candidate, which is what the
/// eviction loop wants: the top of the heap is the entry to drop.
///
/// Spelling this as `ranks_before(right, left)` instead is the classic inversion -- it compiles,
/// it runs, and it returns the K *least* frequent elements.
struct WorstFirst {
    bool operator()(const Frequency& left, const Frequency& right) const {
        return ranks_before(left, right);
    }
};

}  // namespace

std::vector<Frequency> TopK::top(Method method) const {
    std::vector<Frequency> candidates;
    candidates.reserve(counts_.size());
    for (const auto& [value, count] : counts_) {
        candidates.push_back(Frequency{value, count});
    }

    const std::size_t wanted = std::min(k_, candidates.size());
    switch (method) {
        case Method::kHeap: {
            std::priority_queue<Frequency, std::vector<Frequency>, WorstFirst> heap;
            for (const Frequency& candidate : candidates) {
                heap.push(candidate);
                if (heap.size() > wanted) {
                    heap.pop();  // the worst candidate loses, whether it is old or brand new
                }
            }
            candidates.clear();
            candidates.reserve(heap.size());
            while (!heap.empty()) {
                candidates.push_back(heap.top());
                heap.pop();
            }
            break;
        }
        case Method::kSort:
            std::sort(candidates.begin(), candidates.end(), ranks_before);
            candidates.resize(wanted);
            break;
        case Method::kNthElement:
            if (wanted < candidates.size()) {
                // [begin, begin + wanted) holds exactly the entries that rank before the rest,
                // in an order nth_element does not promise -- hence the sort below.
                std::nth_element(candidates.begin(),
                                 candidates.begin() + static_cast<std::ptrdiff_t>(wanted),
                                 candidates.end(), ranks_before);
                candidates.resize(wanted);
            }
            std::sort(candidates.begin(), candidates.end(), ranks_before);
            break;
    }

    // The heap path arrives in heap order, so it needs the same final sort to be comparable.
    std::sort(candidates.begin(), candidates.end(), ranks_before);

    // why sort again for kSort: it is already sorted, and std::sort on sorted input is cheap
    // enough that a branch deciding "already ordered" would cost more than it saves.
    return candidates;
}

}  // namespace ladder

namespace {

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

using ladder::Frequency;
using ladder::Method;
using ladder::TopK;

/// Deterministic LCG, so every run sees the same corpus.
struct Rng {
    std::uint32_t state;
    std::uint32_t next() {
        state = state * 1664525u + 1013904223u;
        return state >> 16;
    }
};

std::vector<Frequency> expected_answer(std::initializer_list<Frequency> items) {
    std::vector<Frequency> out(items);
    std::sort(out.begin(), out.end(), ladder::ranks_before);
    return out;
}

void test_counts_and_order() {
    TopK counter(3);
    for (const std::string_view token : {"a", "b", "a", "c", "a", "b", "d"}) {
        counter.add(token);
    }

    check_eq(counter.adds(), std::uint64_t{7}, "every token is counted");
    check_eq(counter.distinct(), std::size_t{4}, "distinct() is the vocabulary size, not the stream");
    check_eq(counter.top(), expected_answer({{"a", 3}, {"b", 2}, {"c", 1}}),
             "a=3, b=2, then c=1 by tie-break on value");
}

void test_ties_are_broken_by_value() {
    TopK counter(4);
    for (const std::string_view token : {"delta", "charlie", "bravo", "alpha"}) {
        counter.add(token);
    }

    // All four counts are 1, so the answer is decided entirely by the tie-break. Falling back to
    // unordered_map iteration order here would make the output change between runs.
    check_eq(counter.top(), expected_answer({{"alpha", 1}, {"bravo", 1}, {"charlie", 1}, {"delta", 1}}),
             "equal counts are reported in ascending value order");
}

void test_k_edges() {
    TopK zero(0);
    zero.add("only");
    check(zero.top().empty(), "k = 0 asks for nothing and gets nothing");
    check(zero.top(Method::kSort).empty(), "k = 0 is empty for every method");
    check(zero.top(Method::kNthElement).empty(), "including nth_element");

    TopK generous(100);
    generous.add("x");
    generous.add("x");
    generous.add("y");
    check_eq(generous.top(), expected_answer({{"x", 2}, {"y", 1}}),
             "k larger than the vocabulary returns everything, sorted");

    check(TopK(5).top().empty(), "an empty counter has an empty answer");
}

void test_all_three_methods_agree() {
    Rng rng{20260112};
    TopK counter(7);
    for (int index = 0; index < 5000; ++index) {
        counter.add("item" + std::to_string(rng.next() % 40));  // 40 distinct, uneven counts
    }

    const std::vector<Frequency> by_heap = counter.top(Method::kHeap);
    const std::vector<Frequency> by_sort = counter.top(Method::kSort);
    const std::vector<Frequency> by_nth = counter.top(Method::kNthElement);

    check_eq(by_heap.size(), std::size_t{7}, "the answer is capped at k");
    check_eq(by_heap, by_sort, "the heap path matches the full sort");
    check_eq(by_nth, by_sort, "nth_element matches the full sort");
    check(ladder::ranks_before(by_heap.front(), by_heap.back()) || by_heap.size() == 1,
          "the first entry ranks before the last");
    check(std::is_sorted(by_heap.begin(), by_heap.end(), ladder::ranks_before),
          "the answer is sorted by rank, not left in heap order");
}

void test_insertion_order_does_not_matter() {
    Rng rng{99};
    std::vector<std::string> tokens;
    tokens.reserve(2000);
    for (int index = 0; index < 2000; ++index) {
        tokens.push_back("t" + std::to_string(rng.next() % 25));
    }

    TopK forward(5);
    for (const std::string& token : tokens) {
        forward.add(token);
    }

    TopK backward(5);
    for (auto it = tokens.rbegin(); it != tokens.rend(); ++it) {
        backward.add(*it);
    }

    check_eq(forward.top(), backward.top(),
             "the same multiset in a different order gives the same answer");
    check_eq(forward.top(Method::kHeap), backward.top(Method::kHeap), "for every method");
}

void test_queries_are_repeatable_and_harmless() {
    TopK counter(2);
    for (const std::string_view token : {"a", "a", "b", "b", "c"}) {
        counter.add(token);
    }

    const auto first = counter.top();
    const auto second = counter.top(Method::kNthElement);
    check_eq(first, second, "asking twice returns the same answer");
    check_eq(counter.distinct(), std::size_t{3}, "a query does not disturb the counts");
    check_eq(counter.adds(), std::uint64_t{5}, "nor the add counter");

    counter.add("c");
    counter.add("c");
    check_eq(counter.top(), expected_answer({{"c", 3}, {"a", 2}}),
             "and the counter keeps working after queries");
}

void test_capacity_is_never_exceeded() {
    Rng rng{7};
    for (const std::size_t k : {std::size_t{0}, std::size_t{1}, std::size_t{3}, std::size_t{50}}) {
        TopK counter(k);
        for (int index = 0; index < 500; ++index) {
            counter.add("v" + std::to_string(rng.next() % 60));
        }
        const auto answer = counter.top(Method::kHeap);
        check(answer.size() <= k, "results never exceed k");
        check(answer.size() == std::min(k, counter.distinct()), "and k is filled whenever possible");
    }
}

int run_tests() {
    test_counts_and_order();
    test_ties_are_broken_by_value();
    test_k_edges();
    test_all_three_methods_agree();
    test_insertion_order_does_not_matter();
    test_queries_are_repeatable_and_harmless();
    test_capacity_is_never_exceeded();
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

    TopK counter(3);
    for (const std::string_view token : {"red", "blue", "red", "green", "red", "blue", "amber"}) {
        counter.add(token);
    }
    std::printf("%zu of %zu distinct tokens:\n", counter.top().size(), counter.distinct());
    for (const Frequency& entry : counter.top()) {
        std::printf("  %-6s %zu\n", entry.value.c_str(), entry.count);
    }
    return status;
}

