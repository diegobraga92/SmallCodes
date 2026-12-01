/// @file
/// Merge k sorted streams into one sorted stream -- lazily, with O(k) memory.
///
/// The item is about three things that are easy to get wrong:
///
/// * **The heap holds one head per stream, never the data.** A k-way merge that reads a stream
///   into a vector first is O(total) memory and O(total log total) time; keeping only the
///   current head of each stream makes it O(k) memory and O(total log k) time. `buffers()`
///   reports how many heads are pending, and the tests assert it never exceeds `k`.
/// * **Laziness is a testable property, not a hope.** `next()` pulls exactly one element from
///   the stream that won. The tests use a stream that counts its own pulls and assert
///   `pulls == size + 1` per stream -- the `+1` being the probe that discovers exhaustion, which
///   is the unavoidable cost of a pull interface with no `has_next()`.
/// * **Ties need a tiebreak.** With equal keys, `std::priority_queue` may return either, so the
///   output order of equal elements would depend on heap layout. Breaking ties by stream index
///   makes the merge deterministic (and stable across runs), which is why `Node` carries the
///   stream index and `Greater` compares it second.
///
/// The streams are borrowed, not owned: `MergeStream` holds `IntStream*` and the caller keeps
/// them alive. A merge view that owns its inputs cannot be given stack-allocated test streams.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <optional>
#include <queue>
#include <string_view>
#include <utility>
#include <vector>

namespace ladder {

/// A pull-based source of ascending integers.
class IntStream {
public:
    virtual ~IntStream() = default;

    /// The next value, or `std::nullopt` once the stream is exhausted.
    /// Calling `next()` again after exhaustion must keep returning `std::nullopt`.
    [[nodiscard]] virtual std::optional<int> next() = 0;

    /// How many times `next()` has been called -- for testing laziness.
    [[nodiscard]] virtual std::size_t pulls() const { return 0; }
};

/// Merges several ascending streams into one ascending stream.
class MergeStream {
public:
    /// Borrows the streams; they must outlive this object.
    explicit MergeStream(std::vector<IntStream*> streams) : streams_(std::move(streams)) {
        for (std::size_t index = 0; index < streams_.size(); ++index) {
            pull_from(index);
        }
    }

    /// The next smallest value across all streams.
    std::optional<int> next() {
        if (heap_.empty()) {
            return std::nullopt;
        }
        const Node winner = heap_.top();
        heap_.pop();
        pull_from(winner.stream);  // one pull for one output: no speculative reading
        return winner.value;
    }

    /// The value `next()` would return, without consuming it.
    [[nodiscard]] std::optional<int> peek() const {
        if (heap_.empty()) {
            return std::nullopt;
        }
        return heap_.top().value;
    }

    /// Which stream `next()` would take its value from -- what makes the tiebreak observable.
    [[nodiscard]] std::optional<std::size_t> peek_source() const {
        if (heap_.empty()) {
            return std::nullopt;
        }
        return heap_.top().stream;
    }

    /// Heads currently held in memory. Never more than the number of live streams.
    [[nodiscard]] std::size_t buffers() const noexcept { return heap_.size(); }

    [[nodiscard]] std::size_t stream_count() const noexcept { return streams_.size(); }

private:
    struct Node {
        int value;
        std::size_t stream;
    };

    /// Min-heap on `(value, stream)`: smallest value first, ties to the lowest stream index.
    struct Greater {
        bool operator()(const Node& left, const Node& right) const {
            if (left.value != right.value) {
                return left.value > right.value;
            }
            return left.stream > right.stream;
        }
    };

    void pull_from(std::size_t index) {
        if (const auto value = streams_[index]->next()) {
            heap_.push(Node{*value, index});
        }
        // An exhausted stream contributes nothing: its head is simply never refilled.
    }

    std::vector<IntStream*> streams_;  // borrowed
    std::priority_queue<Node, std::vector<Node>, Greater> heap_;
};

/// Convenience: drains a merge into a vector (the non-lazy path, for tests and callers that
/// want everything).
inline std::vector<int> drain(MergeStream& merge) {
    std::vector<int> values;
    while (const auto value = merge.next()) {
        values.push_back(*value);
    }
    return values;
}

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

/// A stream over a fixed ascending vector, counting how often it was pulled.
class VectorStream : public ladder::IntStream {
public:
    explicit VectorStream(std::vector<int> values) : values_(std::move(values)) {}

    std::optional<int> next() override {
        ++pulls_;
        if (position_ >= values_.size()) {
            return std::nullopt;  // stays exhausted: further calls keep returning nullopt
        }
        return values_[position_++];
    }

    [[nodiscard]] std::size_t pulls() const override { return pulls_; }

private:
    std::vector<int> values_;
    std::size_t position_ = 0;
    std::size_t pulls_ = 0;
};

void test_three_streams_interleave() {
    VectorStream a({1, 4, 9});
    VectorStream b({2, 3, 10});
    VectorStream c({0, 5});

    ladder::MergeStream merge({&a, &b, &c});
    check_eq(ladder::drain(merge),
             std::vector<int>({0, 1, 2, 3, 4, 5, 9, 10}),
             "the merged stream is ascending and complete");
    check(merge.next() == std::nullopt, "and exhausted afterwards");
    check_eq(merge.buffers(), std::size_t{0}, "no heads remain in memory");
}

void test_ties_go_to_the_lowest_stream_index() {
    VectorStream first({5});
    VectorStream second({5});
    VectorStream third({5});

    ladder::MergeStream merge({&first, &second, &third});
    // why this matters: with equal keys the heap order is unspecified, so without the index
    // tiebreak this sequence could differ between compilers and between runs.
    check_eq(merge.peek_source(), std::optional<std::size_t>(0), "the first stream wins the tie");
    check_eq(merge.next(), std::optional<int>(5), "the value");
    check_eq(merge.peek_source(), std::optional<std::size_t>(1), "then the second");
    merge.next();
    check_eq(merge.peek_source(), std::optional<std::size_t>(2), "then the third");
    merge.next();
    check(merge.next() == std::nullopt, "all three were consumed once");
}

void test_empty_streams_are_skipped() {
    VectorStream empty_first({});
    VectorStream middle({1, 3});
    VectorStream empty_last({});
    VectorStream tail({2});

    ladder::MergeStream merge({&empty_first, &middle, &empty_last, &tail});
    check_eq(merge.buffers(), std::size_t{2}, "only the two live streams hold a head");
    check_eq(ladder::drain(merge), std::vector<int>({1, 2, 3}), "the empty streams contribute nothing");
}

void test_no_streams_and_all_empty() {
    ladder::MergeStream none({});
    check(none.next() == std::nullopt, "a merge of nothing yields nothing");
    check_eq(none.buffers(), std::size_t{0}, "and holds nothing");
    check(none.peek() == std::nullopt, "peek agrees with next");

    VectorStream a({});
    VectorStream b({});
    ladder::MergeStream empty({&a, &b});
    check(empty.next() == std::nullopt, "a merge of empty streams yields nothing");
}

void test_a_single_stream_is_the_identity() {
    VectorStream only({-3, -1, 0, 7});
    ladder::MergeStream merge({&only});
    check_eq(ladder::drain(merge), std::vector<int>({-3, -1, 0, 7}), "one stream merges to itself");
}

void test_laziness_one_pull_per_output() {
    VectorStream a({1, 4, 9});   // 3 values
    VectorStream b({2, 3, 10});  // 3 values
    VectorStream c({0, 5});      // 2 values

    ladder::MergeStream merge({&a, &b, &c});
    // Construction fills the heap: exactly one probe per stream, nothing more.
    check_eq(a.pulls() + b.pulls() + c.pulls(), std::size_t{3}, "one lookahead pull per stream");
    check_eq(merge.buffers(), std::size_t{3}, "three heads in memory, not eight values");

    static_cast<void>(merge.next());
    check_eq(a.pulls() + b.pulls() + c.pulls(), std::size_t{4},
             "one output costs one input pull, not a refill");
    check_eq(merge.buffers(), std::size_t{3}, "the heap still holds one head per live stream");

    static_cast<void>(ladder::drain(merge));
    // Each stream is pulled once more than its length: the pull that discovers exhaustion.
    check_eq(a.pulls(), std::size_t{4}, "3 values + 1 exhaustion probe");
    check_eq(b.pulls(), std::size_t{4}, "same for the second stream");
    check_eq(c.pulls(), std::size_t{3}, "2 values + 1 exhaustion probe");
}

void test_memory_stays_bounded_by_k() {
    std::vector<std::unique_ptr<VectorStream>> streams;
    std::vector<ladder::IntStream*> borrowed;
    for (int stream = 0; stream < 6; ++stream) {
        std::vector<int> values;
        for (int value = 0; value < 50; ++value) {
            values.push_back(value * 6 + stream);
        }
        streams.push_back(std::make_unique<VectorStream>(std::move(values)));
        borrowed.push_back(streams.back().get());
    }

    ladder::MergeStream merge(borrowed);
    int over_bound = 0;
    std::size_t emitted = 0;
    std::optional<int> previous;
    while (const auto value = merge.next()) {
        ++emitted;
        if (merge.buffers() > borrowed.size()) {
            ++over_bound;
        }
        // Ascending output, checked value by value rather than at the end.
        if (previous && *value < *previous) {
            ++over_bound;
        }
        previous = value;
    }

    check_eq(over_bound, 0, "the heap never exceeded one head per stream, and stayed sorted");
    check_eq(emitted, std::size_t{300}, "every value came through (6 streams x 50 values)");
}

void test_property_against_a_full_sort() {
    // A hand-rolled LCG keeps the workload identical on every run.
    std::uint32_t state = 4242;
    const auto next = [&state] {
        state = state * 1664525u + 1013904223u;
        return state >> 16;
    };

    constexpr std::size_t kStreams = 32;
    std::vector<std::unique_ptr<VectorStream>> streams;
    std::vector<ladder::IntStream*> borrowed;
    std::vector<int> everything;

    for (std::size_t stream = 0; stream < kStreams; ++stream) {
        std::vector<int> values;
        const std::size_t length = next() % 40;
        for (std::size_t index = 0; index < length; ++index) {
            values.push_back(static_cast<int>(next() % 1000));
        }
        std::sort(values.begin(), values.end());  // each stream must be ascending
        everything.insert(everything.end(), values.begin(), values.end());
        streams.push_back(std::make_unique<VectorStream>(std::move(values)));
        borrowed.push_back(streams.back().get());
    }

    std::sort(everything.begin(), everything.end());
    ladder::MergeStream merge(borrowed);
    check_eq(ladder::drain(merge), everything,
             "the k-way merge equals a full sort of the same multiset");
    check_eq(merge.buffers(), std::size_t{0}, "and it drained completely");
}

int run_tests() {
    test_three_streams_interleave();
    test_ties_go_to_the_lowest_stream_index();
    test_empty_streams_are_skipped();
    test_no_streams_and_all_empty();
    test_a_single_stream_is_the_identity();
    test_laziness_one_pull_per_output();
    test_memory_stays_bounded_by_k();
    test_property_against_a_full_sort();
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

    VectorStream a({1, 4, 7});
    VectorStream b({2, 3, 8});
    ladder::MergeStream merge({&a, &b});
    const auto merged = ladder::drain(merge);
    std::printf("merged %zu values, first=%d last=%d pulls=%zu+%zu\n", merged.size(),
                merged.front(), merged.back(), a.pulls(), b.pulls());
    return status;
}
