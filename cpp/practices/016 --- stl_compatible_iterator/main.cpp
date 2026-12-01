/// @file
/// An input iterator over the valid integers of a text stream, made compatible with `<ranges>`.
///
/// The seed (`examples/file_int_iter.cpp`) had `operator*`, prefix `operator++` and `operator!=`
/// and nothing else. That is enough to drive a `for` loop and nothing else: `std::distance`,
/// `std::copy` and every `std::ranges::` algorithm reject it, because an iterator is a *contract*
/// with six more parts than the seed implemented.
///
/// * **The traits are the contract.** `value_type`, `difference_type`, `iterator_concept` (and the
///   legacy `iterator_category`), default-constructibility, `operator==`, and a post-increment. Miss
///   one and the failure is a 60-line concept diagnostic at the *call site*, never at the class.
/// * **`default_initializable` is not decoration.** C++20 requires it, and it must mean
///   "past-the-end" -- that is what lets a default-constructed iterator be `end()`.
/// * **A sentinel is a type, not an iterator.** `end()` returns a bare `sentinel`, not a second
///   iterator carrying a null stream pointer. `std::sentinel_for` makes `ranges::distance`,
///   `ranges::copy` and `ranges::fold_left` accept the pair -- and makes illegal states
///   unrepresentable.
/// * **Single-pass is a promise, not a limitation to work around.** The current value is cached, so
///   `*it` stays valid until `++it`, but two copies share one stream: advancing one silently
///   consumes input for the other. `static_assert(!std::forward_iterator<...>)` documents that the
///   type is not safe to use where a multipass iterator is required.
/// * **`std::views::istream<int>` is not this iterator.** It reads with `operator>>`, so it takes
///   `2u1` as 2 and stops at the first malformed line instead of skipping it -- the task says
///   *discard*, which is exactly what `parse_int_line` does.
/// * **`operator->` needs a proxy** because `*it` returns a value, not a reference. An input
///   iterator whose reference is a prvalue cannot hand out a stable address.

#include <algorithm>
#include <concepts>
#include <cstddef>
#include <cstdio>
#include <cstdint>
#include <istream>
#include <iterator>
#include <ranges>
#include <sstream>
#include <string>
#include <string_view>
#include <vector>

namespace ladder {

/// Largest magnitude the task accepts, in either direction.
inline constexpr int kMaxMagnitude = 1'000'000'000;

namespace detail {

/// `char` is signed on most platforms, so `std::isspace(line[i])` with a byte >= 0x80 is undefined
/// behaviour -- the classic `string_view` scan bug. Casting to `unsigned char` first is the fix.
[[nodiscard]] inline bool is_space(char c) noexcept {
    const unsigned char byte = static_cast<unsigned char>(c);
    return byte == ' ' || byte == '\t' || byte == '\r' || byte == '\v' || byte == '\f';
}

[[nodiscard]] inline bool is_digit(char c) noexcept { return c >= '0' && c <= '9'; }

}  // namespace detail

/// Parse one line as the task allows: optional surrounding blanks, optional sign, digits only, no
/// leading zeros, magnitude within `kMaxMagnitude`. Returns false for every other line.
[[nodiscard]] inline bool parse_int_line(std::string_view line, int& out) noexcept {
    std::size_t index = 0;
    while (index < line.size() && detail::is_space(line[index])) {
        ++index;
    }
    if (index == line.size()) {
        return false;  // empty or blank-only line
    }

    int sign = 1;
    if (line[index] == '+' || line[index] == '-') {
        sign = line[index] == '-' ? -1 : 1;
        ++index;
    }
    if (index == line.size() || !detail::is_digit(line[index])) {
        return false;  // a bare sign, or "2u1" starting with a letter
    }

    // "0" is the only number allowed to start with a zero: "00" and "007" are rejected, and "-0"
    // stays valid under the strict reading of "no leading zeros unless the value is zero".
    if (line[index] == '0' && index + 1 < line.size() && detail::is_digit(line[index + 1])) {
        return false;
    }

    long long magnitude = 0;
    while (index < line.size() && detail::is_digit(line[index])) {
        magnitude = magnitude * 10 + (line[index] - '0');
        if (magnitude > kMaxMagnitude) {
            return false;  // bails at 10^9 + 1, so the accumulator never overflows
        }
        ++index;
    }

    while (index < line.size() && detail::is_space(line[index])) {
        ++index;
    }
    if (index != line.size()) {
        return false;  // "2u1", "23.9", "7 7": something that is not a blank follows the digits
    }

    out = static_cast<int>(sign * magnitude);
    return true;
}

}  // namespace ladder

namespace ladder {

/// An input range over the valid integers of a stream, plus the two types that make it one.
class IntReader {
public:
    explicit IntReader(std::istream& in) noexcept : in_(&in) {}

    /// Dereference proxy: `*it` is a prvalue `int`, so `it->` has no address to return.
    struct ArrowProxy {
        int value;
        [[nodiscard]] const int* operator->() const noexcept { return &value; }
    };

    /// Single-pass iterator: reads ahead to the next valid line on construction and on `++`.
    class iterator {
    public:
        // The trait block. Without all of these the class is not an iterator, only something that
        // happens to support `*it` inside a `for` loop.
        using value_type = int;
        using difference_type = std::ptrdiff_t;
        using iterator_concept = std::input_iterator_tag;
        using iterator_category = std::input_iterator_tag;  // legacy algorithms still read this
        using pointer = const int*;
        using reference = int;  // by value: an input iterator may return a prvalue

        /// Past-the-end. Required by `std::input_iterator` and *means* something: `end() == iterator{}`.
        iterator() noexcept = default;

        explicit iterator(std::istream& in) : in_(&in) { skip_to_next_valid(); }

        [[nodiscard]] int operator*() const noexcept { return value_; }
        [[nodiscard]] ArrowProxy operator->() const noexcept { return ArrowProxy{value_}; }

        iterator& operator++() {
            skip_to_next_valid();
            return *this;
        }

        /// `void`, deliberately: returning `iterator` would advertise multipass, which would be a
        /// lie -- two copies share one stream.
        void operator++(int) { skip_to_next_valid(); }

        [[nodiscard]] bool at_end() const noexcept { return in_ == nullptr; }

        friend bool operator==(const iterator& left, const iterator& right) noexcept {
            return left.in_ == right.in_;
        }

    private:
        /// Read lines until one parses, or the stream ends. On end, `in_` becomes null so that the
        /// iterator compares equal to the sentinel and `*it` is never called on stale data.
        void skip_to_next_valid() {
            std::string line;
            while (in_ != nullptr && std::getline(*in_, line)) {
                if (parse_int_line(line, value_)) {
                    return;
                }
            }
            in_ = nullptr;
        }

        std::istream* in_ = nullptr;
        int value_ = 0;
    };

    /// A distinct type, not an iterator: `std::sentinel_for` is what lets the ranges algorithms
    /// accept a half-open `[begin, end)` whose two ends are different types.
    struct sentinel {};

    [[nodiscard]] iterator begin() { return iterator(*in_); }
    [[nodiscard]] sentinel end() const noexcept { return {}; }

private:
    std::istream* in_ = nullptr;
};

[[nodiscard]] inline bool operator==(const IntReader::iterator& it, IntReader::sentinel) noexcept {
    return it.at_end();
}

[[nodiscard]] inline bool operator==(IntReader::sentinel tag, const IntReader::iterator& it) noexcept {
    return it == tag;  // both directions: `sentinel_for` requires weakly-equality-comparable-with
}

}  // namespace ladder

// The claims above, checked by the compiler instead of by a comment.
static_assert(std::input_iterator<ladder::IntReader::iterator>,
              "iterator must satisfy std::input_iterator: six traits, default-constructible, ==, ++");
static_assert(std::sentinel_for<ladder::IntReader::sentinel, ladder::IntReader::iterator>,
              "the sentinel must be weakly equality comparable with the iterator, both ways");
static_assert(std::ranges::input_range<ladder::IntReader>,
              "IntReader must be usable as a range: begin()/end() members are enough");
static_assert(!std::forward_iterator<ladder::IntReader::iterator>,
              "single-pass by construction: copies share one stream, so multipass would be a lie");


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

using ladder::IntReader;
using ladder::parse_int_line;

/// A corpus with every kind of line the task talks about, in one place.
constexpr std::string_view kMixed =
    "42\n"           // valid
    "2u1\n"          // trailing garbage
    "23.9\n"         // not an integer
    "#12\n"          // not a number
    "00\n"           // leading zero
    "++1\n"          // double sign
    "2000000000\n"   // out of range
    "  -42  \n"      // blanks around a negative number
    "\t7\n"          // tab is blank too
    "\n"             // blank line
    "0\n"            // zero is valid, and so is a lone digit
    "+13\n";         // explicit plus

std::istringstream stream_of(std::string_view text) { return std::istringstream{std::string(text)}; }

std::vector<int> drain(IntReader& reader) {
    std::vector<int> values;
    for (const int value : reader) {
        values.push_back(value);
    }
    return values;
}

void test_parse_table() {
    struct Case {
        std::string_view line;
        bool valid;
        int value;
    };
    const Case cases[] = {
        {"0", true, 0},          {"-0", true, 0},        {"7", true, 7},
        {"+7", true, 7},         {"-7", true, -7},       {"  7  ", true, 7},
        {"\t42\t", true, 42},    {"1000000000", true, 1000000000},
        {"-1000000000", true, -1000000000},
        {"1000000001", false, 0}, {"-1000000001", false, 0}, {"2000000000", false, 0},
        {"00", false, 0},        {"007", false, 0},      {"2u1", false, 0},
        {"23.9", false, 0},      {"#12", false, 0},      {"++1", false, 0},
        {"", false, 0},          {"   ", false, 0},      {"+", false, 0},
        {"-", false, 0},         {"7 7", false, 0},      {"7x", false, 0},
    };

    for (const Case& entry : cases) {
        int parsed = -1;
        const bool valid = parse_int_line(entry.line, parsed);
        if (valid != entry.valid) {
            std::fprintf(stderr, "FAIL: '%.*s' should be %s\n", static_cast<int>(entry.line.size()),
                         entry.line.data(), entry.valid ? "accepted" : "rejected");
            ++failures;
            continue;
        }
        if (valid && parsed != entry.value) {
            std::fprintf(stderr, "FAIL: '%.*s' parsed as %d, expected %d\n",
                         static_cast<int>(entry.line.size()), entry.line.data(), parsed, entry.value);
            ++failures;
        }
    }

    // The bound is inclusive on both ends; the test above only proves the ends are accepted, so
    // check that the next integer out is rejected for the right reason (magnitude, not syntax).
    int parsed = 0;
    check(!parse_int_line("1000000001", parsed), "one past the bound is rejected");
    check(parse_int_line("1000000000", parsed) && parsed == 1000000000, "and the bound itself is not");
}

void test_skips_invalid_lines_and_keeps_order() {
    std::istringstream input = stream_of(kMixed);
    IntReader reader(input);

    const std::vector<int> expected{42, -42, 7, 0, 13};
    check_eq(drain(reader), expected, "invalid lines are discarded, valid ones keep their order");
}

void test_empty_streams_read_nothing() {
    for (const std::string_view text : {std::string_view{}, std::string_view{"\n\n"}, std::string_view{"oops\nnope\n--1\n"}}) {
        std::istringstream input = stream_of(text);
        IntReader reader(input);
        check(reader.begin() == reader.end(), "a stream with no valid integer is an empty range");
        check_eq(std::ranges::distance(reader), std::ptrdiff_t{0}, "and has distance zero");
    }
}

void test_default_constructed_iterator_is_end() {
    std::istringstream input = stream_of(kMixed);
    IntReader reader(input);

    const IntReader::iterator fresh;  // default: past-the-end, as C++20 demands
    check(fresh == reader.end(), "a default-constructed iterator compares equal to end()");
    check(reader.end() == fresh, "in both directions");
    check(fresh == IntReader::iterator{}, "and to every other default-constructed one");
    check(!(reader.begin() == reader.end()), "while a real position does not");
}

// The trait *types*, checked by the compiler: a `difference_type` of `int` on a large input, or a
// `reference` of `const int&` that dangles, is what breaks generic code silently.
static_assert(std::same_as<std::iter_value_t<ladder::IntReader::iterator>, int>);
static_assert(std::same_as<std::iter_reference_t<ladder::IntReader::iterator>, int>);
static_assert(std::same_as<std::iter_difference_t<ladder::IntReader::iterator>, std::ptrdiff_t>);
static_assert(std::same_as<std::ranges::range_value_t<ladder::IntReader>, int>);

void test_ranges_algorithms_accept_it() {
    std::istringstream distance_input = stream_of(kMixed);
    IntReader distance_reader(distance_input);
    check_eq(std::ranges::distance(distance_reader), std::ptrdiff_t{5},
             "ranges::distance accepts the iterator/sentinel pair");

    std::istringstream copy_input = stream_of(kMixed);
    IntReader copy_reader(copy_input);
    std::vector<int> copied;
    std::ranges::copy(copy_reader, std::back_inserter(copied));
    check_eq(copied, std::vector<int>{42, -42, 7, 0, 13}, "ranges::copy fills a vector in order");

    std::istringstream max_input = stream_of(kMixed);
    IntReader max_reader(max_input);
    check_eq(std::ranges::max(max_reader), 42, "ranges::max sees every valid integer");

    std::istringstream count_input = stream_of(kMixed);
    IntReader count_reader(count_input);
    check_eq(std::ranges::count_if(count_reader, [](int value) { return value < 0; }),
             std::ptrdiff_t{1}, "and so does count_if with a projection-free predicate");

    // The C++03 pair constructor cannot be used here: it wants both ends to be the same type, and
    // the whole point of a sentinel is that they are not. `ranges::to` is the C++23 answer.
    std::istringstream to_input = stream_of(kMixed);
    IntReader to_reader(to_input);
    check_eq(std::ranges::to<std::vector<int>>(to_reader), copied,
             "ranges::to<std::vector>() materialises the range in one call");
}

void test_single_pass_copies_share_the_stream() {
    std::istringstream input = stream_of("1\n2\n3\n");
    IntReader reader(input);

    IntReader::iterator first = reader.begin();
    IntReader::iterator copy = first;  // same stream, same cached value
    check_eq(*copy, 1, "a copy starts at the same position");

    ++copy;
    check_eq(*first, 1, "*it stays valid until ++it, even after a copy moved on");
    check_eq(*copy, 2, "the copy is at the next valid integer");

    ++first;  // the copy already consumed "2", so this reads "3"
    check_eq(*first, 3, "advancing a copy silently consumes an element for the original");
    ++first;
    check(first == reader.end(), "and the stream is exhausted one element early");
}

void test_istream_view_is_not_this_iterator() {
    // The library's own "integers from a stream" view reads with operator>>: it accepts the numeric
    // prefix of "2u1", and the first malformed line ends the range instead of being skipped.
    constexpr std::string_view text = "2u1\n23.9\n#12\n-42\n";

    std::istringstream library_input = stream_of(text);
    std::vector<int> via_library;
    for (const int value : std::views::istream<int>(library_input)) {
        via_library.push_back(value);
    }
    check_eq(via_library, std::vector<int>{2},
             "views::istream accepts the prefix of \"2u1\" and then stops: \"u1\" fails to parse");

    std::istringstream reader_input = stream_of(text);
    IntReader reader(reader_input);
    check_eq(drain(reader), std::vector<int>{-42},
             "the task's parser rejects the three bad lines and keeps reading");
}

void test_arrow_proxy() {
    std::istringstream input = stream_of("99\n");
    IntReader reader(input);
    const IntReader::iterator it = reader.begin();

    const IntReader::ArrowProxy proxy = it.operator->();
    check_eq(proxy.value, 99, "operator-> returns a proxy carrying the current value");
    check_eq(*proxy.operator->(), 99, "whose pointer is stable for as long as the proxy lives");
}

int run_tests() {
    test_parse_table();
    test_skips_invalid_lines_and_keeps_order();
    test_empty_streams_read_nothing();
    test_default_constructed_iterator_is_end();
    test_ranges_algorithms_accept_it();
    test_single_pass_copies_share_the_stream();
    test_istream_view_is_not_this_iterator();
    test_arrow_proxy();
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

    std::istringstream input = stream_of("10\n2u1\n-7\n 8 \n00\n2000000001\n-1000000000\n");
    IntReader reader(input);

    std::printf("%td valid integer(s) in %zu line(s):\n", std::ranges::distance(reader),
                std::size_t{7});
    std::istringstream replay = stream_of("10\n2u1\n-7\n 8 \n00\n2000000001\n-1000000000\n");
    IntReader second(replay);
    std::printf("  values:");
    for (const int value : second) {
        std::printf(" %d", value);
    }
    std::printf("\n");

    std::istringstream again = stream_of("10\n2u1\n-7\n 8 \n00\n2000000001\n-1000000000\n");
    IntReader third(again);
    std::printf("  via ranges::to : ");
    for (const int value : std::ranges::to<std::vector<int>>(third)) {
        std::printf(" %d", value);
    }
    std::printf("\n");
    return status;
}

