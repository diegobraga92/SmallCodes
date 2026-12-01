/// @file
/// The median of a stream, in O(log n) per insert and O(1) per query.
///
/// The trick is to stop thinking about "the middle element" and start thinking about **a
/// partition**: keep the smaller half in a max-heap and the larger half in a min-heap. The
/// median is then whatever sits on the boundary -- the max of the lower half, or the average of
/// the two boundary values. No element's absolute rank is ever computed.
///
/// What the item teaches:
///
/// * **The invariant is a shape plus an order.** `lower.size() == upper.size()` or
///   `lower.size() == upper.size() + 1` (the lower half may hold the odd extra), *and* every
///   value in `lower` <= every value in `upper`. `invariant_holds()` checks both, and every test
///   calls it after each insert.
/// * **Rebalancing is one move, not a sort.** After any insert the sizes differ by at most two,
///   so a single pop-and-push restores the shape. Re-sorting, or re-partitioning, is the O(n log
///   n)-per-insert answer this replaces.
/// * **The average of two ints is computed in double.** `(a + b) / 2` overflows for large
///   `int`s and truncates for odd sums; casting *before* adding fixes both, and the overflow
///   test uses `INT_MAX` to prove it.
/// * **Which heap keeps the extra bit is a convention, not an accident.** It is documented
///   (`lower` keeps it) because `median()` reads that asymmetry to decide between one value and
///   two -- an undocumented convention here becomes a wrong sign in the output.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <functional>
#include <optional>
#include <queue>
#include <string_view>
#include <vector>

namespace ladder {

/// Running median over a stream of integers.
class MedianTracker {
public:
    /// Adds one value in O(log n).
    void add(int value) {
        // The partition rule: values <= the current boundary go to the lower half. On an empty
        // tracker there is no boundary, so the first value starts the lower half.
        if (lower_.empty() || value <= lower_.top()) {
            lower_.push(value);
        } else {
            upper_.push(value);
        }
        rebalance();
    }

    /// The median, or `std::nullopt` when nothing has been added.
    [[nodiscard]] std::optional<double> median() const {
        if (lower_.empty()) {
            return std::nullopt;
        }
        if (lower_.size() > upper_.size()) {
            return static_cast<double>(lower_.top());  // odd count: the extra value in lower_
        }
        // Even count: the median is the mean of the two boundary values. Cast first: adding the
        // two ints would overflow near INT_MAX, and integer division would truncate an odd sum.
        return (static_cast<double>(lower_.top()) + static_cast<double>(upper_.top())) / 2.0;
    }

    [[nodiscard]] std::size_t size() const noexcept { return lower_.size() + upper_.size(); }
    [[nodiscard]] bool empty() const noexcept { return lower_.empty() && upper_.empty(); }

    /// Largest value of the lower half (the boundary from below).
    [[nodiscard]] int lower_max() const { return lower_.top(); }
    /// Smallest value of the upper half (the boundary from above).
    [[nodiscard]] int upper_min() const { return upper_.top(); }

    /// Shape and order both hold: sizes differ by at most one (lower holding the extra), and no
    /// element of the lower half exceeds any element of the upper half.
    [[nodiscard]] bool invariant_holds() const {
        if (lower_.size() < upper_.size() || lower_.size() > upper_.size() + 1) {
            return false;
        }
        if (upper_.empty()) {
            return true;
        }
        // Copies: a priority_queue exposes no iteration, which is exactly why the check lives
        // inside the class rather than in the test.
        const std::vector<int> lower = drain(lower_);
        const std::vector<int> upper = drain(upper_);
        for (const int value : lower) {
            if (value > upper.front()) {
                return false;
            }
        }
        return true;
    }

private:
    /// Restores the shape invariant after an insert, with at most one move.
    void rebalance() {
        // why one move is enough: an insert changes exactly one side's size by one, so the
        // imbalance can never exceed 2.
        if (lower_.size() > upper_.size() + 1) {
            upper_.push(lower_.top());
            lower_.pop();
        } else if (upper_.size() > lower_.size()) {
            lower_.push(upper_.top());
            upper_.pop();
        }
    }

    template <class Queue>
    static std::vector<int> drain(Queue queue) {  // by value: the caller keeps its heap intact
        std::vector<int> values;
        values.reserve(queue.size());
        while (!queue.empty()) {
            values.push_back(queue.top());
            queue.pop();
        }
        return values;
    }

    std::priority_queue<int> lower_;  // max-heap: the smaller half, top() is its maximum
    std::priority_queue<int, std::vector<int>, std::greater<int>> upper_;  // min-heap: top() is
                                                                          // its minimum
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

using ladder::MedianTracker;

void test_odd_count_returns_the_middle_value() {
    MedianTracker tracker;
    check(!tracker.median().has_value(), "an empty tracker has no median");

    tracker.add(5);
    check_eq(tracker.median(), std::optional<double>(5.0), "one value is its own median");

    tracker.add(1);
    check_eq(tracker.median(), std::optional<double>(3.0), "the mean of 1 and 5");
    check(tracker.invariant_holds(), "invariant after two inserts");

    tracker.add(3);
    check_eq(tracker.median(), std::optional<double>(3.0), "the middle of {1,3,5}");
    check(tracker.invariant_holds(), "invariant after three inserts");
    check_eq(tracker.size(), std::size_t{3}, "three values stored");
}

void test_even_count_returns_the_mean_of_the_middle_two() {
    MedianTracker tracker;
    tracker.add(1);
    tracker.add(2);
    check_eq(tracker.median(), std::optional<double>(1.5), "{1,2} -> 1.5");

    tracker.add(3);
    tracker.add(4);
    check_eq(tracker.median(), std::optional<double>(2.5), "{1,2,3,4} -> 2.5");
    check(tracker.invariant_holds(), "invariant after four inserts");
}

void test_insertion_order_does_not_matter() {
    MedianTracker ascending;
    MedianTracker descending;
    MedianTracker shuffled;
    for (int value = 1; value <= 9; ++value) {
        ascending.add(value);
        descending.add(10 - value);
    }
    for (const int value : {7, 1, 9, 3, 5, 2, 8, 4, 6}) {
        shuffled.add(value);
    }

    check_eq(ascending.median(), std::optional<double>(5.0), "ascending input");
    check_eq(descending.median(), std::optional<double>(5.0), "descending input");
    check_eq(shuffled.median(), std::optional<double>(5.0), "shuffled input");
    check(ascending.invariant_holds() && descending.invariant_holds() &&
              shuffled.invariant_holds(),
          "all three trackers keep the invariant");
}

void test_duplicates_and_negatives() {
    MedianTracker duplicates;
    for (int index = 0; index < 4; ++index) {
        duplicates.add(2);
    }
    check_eq(duplicates.median(), std::optional<double>(2.0), "four 2s have median 2");
    check(duplicates.invariant_holds(), "duplicates do not break the partition");

    MedianTracker mixed;
    mixed.add(1);
    mixed.add(1);
    mixed.add(2);
    check_eq(mixed.median(), std::optional<double>(1.0), "{1,1,2} -> 1");
    check(mixed.invariant_holds(), "equal values may live in either half");

    MedianTracker negatives;
    for (const int value : {-5, -1, 0}) {
        negatives.add(value);
    }
    check_eq(negatives.median(), std::optional<double>(-1.0), "negatives are not special");
    check(negatives.invariant_holds(), "invariant with negative values");
}

void test_large_values_do_not_overflow() {
    MedianTracker tracker;
    tracker.add(2147483647);  // INT_MAX
    tracker.add(2147483646);  // INT_MAX - 1

    // The average is computed in double: (a + b) in int would overflow to a negative number,
    // and / 2 would then truncate. The exact expected value is 2147483646.5.
    check_eq(tracker.median(), std::optional<double>(2147483646.5),
             "the mean of two huge ints must not overflow");
    check(tracker.invariant_holds(), "invariant with extreme values");
}

void test_property_against_a_reference_median() {
    // A hand-rolled LCG keeps the workload identical on every run.
    std::uint32_t state = 12345;
    const auto next = [&state] {
        state = state * 1664525u + 1013904223u;
        return state >> 16;
    };

    MedianTracker tracker;
    std::vector<int> values;
    int mismatches = 0;
    int invariant_breaks = 0;

    for (int step = 0; step < 2000; ++step) {
        const int value = static_cast<int>(next() % 200) - 100;  // -100..99
        tracker.add(value);
        values.push_back(value);
        if (!tracker.invariant_holds()) {
            ++invariant_breaks;
        }

        std::vector<int> sorted = values;
        std::sort(sorted.begin(), sorted.end());
        const std::size_t middle = sorted.size() / 2;
        const double expected =
            sorted.size() % 2 == 1
                ? static_cast<double>(sorted[middle])
                : (static_cast<double>(sorted[middle - 1]) + static_cast<double>(sorted[middle])) /
                      2.0;
        if (tracker.median() != std::optional<double>(expected)) {
            ++mismatches;
        }
    }

    check_eq(invariant_breaks, 0, "the shape and order invariant held for all 2000 inserts");
    check_eq(mismatches, 0, "every median matched a full sort of the same prefix");
}

int run_tests() {
    test_odd_count_returns_the_middle_value();
    test_even_count_returns_the_mean_of_the_middle_two();
    test_insertion_order_does_not_matter();
    test_duplicates_and_negatives();
    test_large_values_do_not_overflow();
    test_property_against_a_reference_median();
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

    ladder::MedianTracker tracker;
    for (const int value : {7, 1, 9, 3, 5}) {
        tracker.add(value);
        std::printf("after %d: median=%.1f\n", value, *tracker.median());
    }
    return status;
}
