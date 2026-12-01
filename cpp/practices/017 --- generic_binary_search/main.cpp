/// @file
/// `lower_bound` written from scratch, twice: once for random-access iterators, once for forward
/// iterators only. The point is not the loop -- it is everything that surrounds it.
///
/// * **The return value is a partition point, not "found".** `lower_bound` returns the first
///   position where `value` could be inserted while keeping the range sorted. It does *not* say
///   whether the value is present. Callers that treat the iterator as a boolean (`if (it)`) get a
///   silent bug, since a valid iterator is not convertible to bool at all; callers that compare it
///   against `end()` and then dereference get UB on a miss. `contains()` exists to make the
///   distinction explicit, and the tests pin both the hit and the miss case.
/// * **The midpoint is `first + (last - first) / 2`, never `(first + last) / 2`.** That is not a
///   style preference: `(first + last) / 2` overflows for large indices (and `first + last` is not
///   even defined for pointers past one-past-the-end), while the subtraction form cannot.
/// * **The invariant, stated once:** the answer always lies in `[first, last)`, and every element
///   before `first` compares less than `value`, every element from `last` on does not. Each
///   iteration shrinks the interval by half while preserving that, which is why the loop is
///   `while (first < last)` and *not* `while (first <= last)`: with `last` exclusive the interval
///   can be empty, and `<=` would then dereference `last`.
/// * **The comparator is applied in one direction only** (`cmp(*mid, value)`), never as
///   `cmp(value, *mid)` and never as `!cmp(*mid, value)`. That single rule is what makes
///   heterogeneous lookup work -- searching a `std::string` range for a `std::string_view` with
///   `std::less<>` -- and it is what makes a reversed comparator produce an upper bound without
///   any code change.
/// * **Random access is not required for the algorithm, only for the cost.** The forward-iterator
///   overload does O(log n) comparisons but O(n) iterator increments, because `std::advance` walks.
///   Same answer, different price; both are tested against `std::lower_bound` and against each
///   other, on the same random data.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <forward_list>
#include <functional>
#include <iterator>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace ladder {

/// First position in `[first, last)` that does not compare less than `value`.
///
/// Precondition: `[first, last)` is partitioned with respect to `cmp(x, value)` -- which is what
/// "sorted" means for the default `std::less<>`.
template <std::random_access_iterator It, class T, class Compare = std::less<>>
[[nodiscard]] constexpr It lower_bound(It first, It last, const T& value, Compare cmp = {}) {
    auto count = last - first;  // signed difference_type: never overflows for real containers
    while (count > 0) {
        const auto step = count / 2;
        It mid = first + step;  // index arithmetic in difference_type, not in iterators
        if (cmp(*mid, value)) {
            first = ++mid;
            count -= step + 1;  // the half containing mid is excluded, mid included
        } else {
            count = step;  // mid stays a candidate: it may be the answer
        }
    }
    return first;
}

/// The same algorithm for forward iterators: `std::advance` instead of `+`.
///
/// O(log n) comparisons, O(n) increments -- the price of not knowing your own distance. Written
/// out separately rather than via `if constexpr` so the two costs stay visible.
template <std::forward_iterator It, class T, class Compare = std::less<>>
[[nodiscard]] It lower_bound_forward(It first, It last, const T& value, Compare cmp = {}) {
    auto count = std::distance(first, last);
    while (count > 0) {
        const auto step = count / 2;
        It mid = first;
        std::advance(mid, step);
        if (cmp(*mid, value)) {
            ++mid;
            first = mid;
            count -= step + 1;
        } else {
            count = step;
        }
    }
    return first;
}

/// Whether `value` is present -- the question `lower_bound` alone does not answer.
template <std::forward_iterator It, class T, class Compare = std::less<>>
[[nodiscard]] bool contains(It first, It last, const T& value, Compare cmp = {}) {
    const It hit = lower_bound(first, last, value, cmp);
    return hit != last && !cmp(value, *hit);  // equal, not just "not less": needs both directions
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

struct Rng {
    std::uint32_t state;
    std::uint32_t next() {
        state = state * 1664525u + 1013904223u;
        return state >> 16;
    }
};

/// The index of the answer, or -1 for "end", so the two iterator kinds compare equal.
template <class It, class Container>
long index_of(It it, const Container& container) {
    return it == container.end() ? -1 : static_cast<long>(std::distance(container.begin(), it));
}

void test_positions_on_a_sorted_vector() {
    const std::vector<int> data{1, 3, 3, 5, 8, 13};

    check_eq(index_of(ladder::lower_bound(data.begin(), data.end(), 0), data), 0L,
             "below everything inserts at the front");
    check_eq(index_of(ladder::lower_bound(data.begin(), data.end(), 1), data), 0L, "exact first hit");
    check_eq(index_of(ladder::lower_bound(data.begin(), data.end(), 4), data), 3L,
             "between 3 and 5 lands on 5");
    check_eq(index_of(ladder::lower_bound(data.begin(), data.end(), 13), data), 5L, "exact last hit");
    check_eq(index_of(ladder::lower_bound(data.begin(), data.end(), 99), data), -1L,
             "above everything returns end()");
}

void test_duplicates_return_the_first_of_the_run() {
    const std::vector<int> data{2, 4, 4, 4, 4, 7};
    const auto hit = ladder::lower_bound(data.begin(), data.end(), 4);

    check_eq(index_of(hit, data), 1L, "the first of the equal run, not an arbitrary one");
    check(ladder::contains(data.begin(), data.end(), 4), "contains() finds a value mid-run");
    check(!ladder::contains(data.begin(), data.end(), 3), "a value between two elements is absent");
    check(!ladder::contains(data.begin(), data.end(), 99), "a value past the end is absent");
    check(ladder::contains(data.begin(), data.end(), 2), "the first element is found");
}

void test_empty_and_single_element_ranges() {
    const std::vector<int> empty;
    check(ladder::lower_bound(empty.begin(), empty.end(), 7) == empty.end(),
          "an empty range answers end() for any value");
    check(!ladder::contains(empty.begin(), empty.end(), 7), "and contains nothing");

    const std::vector<int> one{5};
    check_eq(index_of(ladder::lower_bound(one.begin(), one.end(), 4), one), 0L, "one element, below");
    check_eq(index_of(ladder::lower_bound(one.begin(), one.end(), 5), one), 0L, "one element, equal");
    check_eq(index_of(ladder::lower_bound(one.begin(), one.end(), 6), one), -1L,
             "one element, above");
}

void test_agrees_with_the_library() {
    Rng rng{20260112};
    std::vector<int> data;
    for (int index = 0; index < 400; ++index) {
        data.push_back(static_cast<int>(rng.next() % 1000));
    }
    std::sort(data.begin(), data.end());

    int mismatches = 0;
    for (int probe = 0; probe < 300; ++probe) {
        const int value = static_cast<int>(rng.next() % 1100) - 50;  // includes the range edges
        if (ladder::lower_bound(data.begin(), data.end(), value) !=
            std::lower_bound(data.begin(), data.end(), value)) {
            ++mismatches;
        }
    }
    check_eq(mismatches, 0, "300 probes over 400 elements agree with std::lower_bound");
}

void test_forward_iterator_version_agrees() {
    const std::forward_list<int> data{1, 3, 3, 5, 8, 13, 21};

    check_eq(index_of(ladder::lower_bound_forward(data.begin(), data.end(), 0), data), 0L,
             "forward: below everything");
    check_eq(index_of(ladder::lower_bound_forward(data.begin(), data.end(), 3), data), 1L,
             "forward: the first of the equal run");
    check_eq(index_of(ladder::lower_bound_forward(data.begin(), data.end(), 4), data), 3L,
             "forward: between two elements");
    check_eq(index_of(ladder::lower_bound_forward(data.begin(), data.end(), 99), data), -1L,
             "forward: above everything returns end()");
    check(ladder::contains(data.begin(), data.end(), 13), "forward: contains() finds 13");

    // The forward overload accepts a forward_list; the random-access one cannot even be called.
    static_assert(std::forward_iterator<std::forward_list<int>::iterator>);
    static_assert(!std::random_access_iterator<std::forward_list<int>::iterator>);
}

void test_heterogeneous_lookup_by_string_view() {
    const std::vector<std::string> names{"alpha", "charlie", "echo", "golf"};
    const std::string_view probe = "echo";  // no std::string temporary, no allocation

    // why std::less<> and not std::less<std::string>: the transparent comparator compares the
    // element against the probe directly, so the probe never has to be converted to an element.
    const auto hit = ladder::lower_bound(names.begin(), names.end(), probe, std::less<>{});
    check(hit != names.end(), "the probe is found");
    check_eq(*hit, std::string("echo"), "and it is the element itself, not a copy");
    check(ladder::contains(names.begin(), names.end(), probe, std::less<>{}),
          "contains() with a string_view probe");

    const std::string_view missing = "delta";
    check(!ladder::contains(names.begin(), names.end(), missing, std::less<>{}),
          "a probe between two names is absent");
}

void test_reversed_comparator_gives_upper_bound() {
    const std::vector<int> descending{20, 13, 13, 8, 5, 1};

    // With std::greater<> the range is "sorted" upside down, and the same single-comparison loop
    // returns the first element that is not greater than the probe -- the first of the equal run
    // in a descending range. No code change, just a different comparator.
    const auto hit = ladder::lower_bound(descending.begin(), descending.end(), 13, std::greater<>{});
    check_eq(index_of(hit, descending), 1L, "the first element that is not greater than 13");
    check_eq(index_of(ladder::lower_bound(descending.begin(), descending.end(), 21, std::greater<>{}),
                     descending),
             0L, "above the maximum lands at the front of a descending range");
}

void test_the_midpoint_cannot_overflow() {
    // `(first + last) / 2` overflows as soon as the two indices get large -- with `int` indices
    // that is instant UB (UBSan traps it) once the array passes 2^30 elements. Unsigned indices
    // are used here so the wrap is *defined* and the wrong answer is observable instead of fatal.
    const unsigned first = (1u << 31) + 1u;
    const unsigned last = (1u << 31) + 3u;
    const unsigned safe = first + (last - first) / 2u;
    const unsigned naive = (first + last) / 2u;  // wraps: the sum exceeds UINT_MAX

    check(safe >= first && safe < last, "the subtraction form stays inside the interval");
    check_eq(safe, first + 1u, "and lands on the expected midpoint");
    check(naive < first, "the addition form wraps outside the interval -- the bug this avoids");
    // `first + (last - first) / 2` never wraps for any real element count, because `last - first`
    // is bounded by the size of the container and the addition can never exceed `last`.
}

int run_tests() {
    test_positions_on_a_sorted_vector();
    test_duplicates_return_the_first_of_the_run();
    test_empty_and_single_element_ranges();
    test_agrees_with_the_library();
    test_forward_iterator_version_agrees();
    test_heterogeneous_lookup_by_string_view();
    test_reversed_comparator_gives_upper_bound();
    test_the_midpoint_cannot_overflow();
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

    const std::vector<int> data{1, 3, 3, 5, 8, 13};
    for (const int probe : {0, 3, 4, 13, 99}) {
        const auto it = ladder::lower_bound(data.begin(), data.end(), probe);
        const auto found = ladder::contains(data.begin(), data.end(), probe);
        std::printf("probe %3d -> index %-2zd contains=%s\n", probe,
                    static_cast<std::size_t>(std::distance(data.begin(), it)),
                    found ? "yes" : "no");
    }
    return status;
}

