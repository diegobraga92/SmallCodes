/// @file
/// Parsing log lines with `std::regex`, and the five traps that make it go wrong:
///
/// * **Compile once.** `std::regex` construction parses and compiles the pattern; building one
///   per line turns an O(n) parse into O(n * compile). `LogParser` compiles in its constructor
///   and counts compilations, so a test can assert that 1000 lines cost exactly one compile --
///   and that passing the parser by value would cost many.
/// * **`regex_match` is not `regex_search`.** `regex_match` must consume the *whole* string, so
///   a line with any prefix fails; `regex_search` finds a match anywhere. Both are offered here,
///   with tests showing the same input succeeding for one and failing for the other.
/// * **Greedy swallowing.** `(.*)$` eats everything to the end of the line, trailing spaces
///   included; `(\S.*?)\s*$` captures the message and lets `\s*$` absorb the padding. The item
///   tests a message with trailing spaces and one with interior double spaces: the lazy form
///   strips the first and preserves the second.
/// * **`match[0]` is the whole match.** `smatch` has `groups + 1` entries, so group `n` is
///   `match[n]`, not `match[n-1]`. The test asserts `size() == 4` for a three-group pattern.
/// * **`smatch` refers to the input.** Its sub-matches point into the string that was searched.
///   Returning or storing a `smatch` gives you views into a buffer that may be gone -- the same
///   lifetime problem as item 017 -- so `LogEntry` holds owned `std::string`s, and a test
///   mutates the source after parsing to prove the values are copies.
///
/// `std::regex` is also genuinely slow (it is a backtracking engine, and `ecmascript` grammar is
/// no exception): this item is about using it *correctly*, and the README says when not to use it
/// at all.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <optional>
#include <regex>
#include <string>
#include <string_view>
#include <utility>

namespace ladder {

/// One parsed log line. Every field owns its bytes, so the entry outlives the source line.
struct LogEntry {
    std::string level;
    std::string timestamp;
    std::string message;

    friend bool operator==(const LogEntry& left, const LogEntry& right) {
        return left.level == right.level && left.timestamp == right.timestamp &&
               left.message == right.message;
    }
};

/// The default pattern: `[LEVEL] <timestamp> <message>`, with the message keeping interior
/// spacing but not trailing whitespace.
///
/// Deliberately **unanchored**: `regex_match` already requires the whole string to match, so
/// `^...$` there is redundant -- and inside `regex_search` it is harmful, because `^` would pin
/// the match to the start of the line and turn `search` back into `match`.
inline constexpr std::string_view kDefaultPattern =
    R"(\[([A-Za-z]+)\]\s+(\d{4}-\d{2}-\d{2}T\S+)\s+(\S.*?)\s*)";

/// Compiles the pattern once and parses lines with it.
class LogParser {
public:
    /// Throws `std::regex_error` for an invalid pattern -- see `compile()` for the checked form.
    explicit LogParser(std::string_view pattern = kDefaultPattern)
        : pattern_(std::string(pattern), std::regex::ECMAScript) {
        ++compilations_;  // the expensive step, done exactly once per parser
    }

    LogParser(const LogParser& other) : pattern_(other.pattern_) { ++compilations_; }

    /// The checked form: an invalid pattern is reported, not thrown.
    [[nodiscard]] static std::optional<LogParser> compile(std::string_view pattern) {
        try {
            return LogParser(pattern);
        } catch (const std::regex_error&) {
            return std::nullopt;
        }
    }

    /// The whole line must match; anything else is a nullopt.
    [[nodiscard]] std::optional<LogEntry> parse(const std::string& line) const {
        std::smatch match;
        if (!std::regex_match(line, match, pattern_)) {
            return std::nullopt;
        }
        return to_entry(match);
    }

    /// A match anywhere in the line: `"junk [INFO] ..."` parses here but not in `parse`.
    [[nodiscard]] std::optional<LogEntry> search(const std::string& line) const {
        std::smatch match;
        if (!std::regex_search(line, match, pattern_)) {
            return std::nullopt;
        }
        return to_entry(match);
    }

    /// How many times a pattern has been compiled, across all parsers. Tests reset it.
    [[nodiscard]] static int& compilations() noexcept { return compilations_; }

private:
    /// Copies the sub-matches out of the input. `match[n]` is group `n`, and `match[0]` is the
    /// whole match -- which is why the first group is `match[1]`.
    [[nodiscard]] static LogEntry to_entry(const std::smatch& match) {
        return LogEntry{match[1].str(), match[2].str(), match[3].str()};
    }

    std::regex pattern_;

    static inline int compilations_ = 0;
};

/// Formats an entry back into the canonical line, so a round trip can be asserted.
[[nodiscard]] inline std::string format(const LogEntry& entry) {
    return "[" + entry.level + "] " + entry.timestamp + " " + entry.message;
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

void test_parses_a_well_formed_line() {
    const ladder::LogParser parser;
    const auto entry = parser.parse("[INFO] 2026-01-12T10:30:00 server started");

    check(entry.has_value(), "a canonical line parses");
    check_eq(entry->level, std::string("INFO"), "the first group is the level");
    check_eq(entry->timestamp, std::string("2026-01-12T10:30:00"), "the second is the timestamp");
    check_eq(entry->message, std::string("server started"), "the third is the message");
}

void test_trailing_spaces_are_stripped_interior_ones_are_not() {
    const ladder::LogParser parser;

    const auto padded = parser.parse("[WARN] 2026-01-12T10:30:00 disk 90% full   ");
    check(padded.has_value(), "trailing whitespace does not break the parse");
    check_eq(padded->message, std::string("disk 90% full"),
             "the lazy capture stops before the trailing run");

    const auto interior = parser.parse("[WARN] 2026-01-12T10:30:00 two  spaces  inside");
    check(interior.has_value(), "interior spacing is fine");
    check_eq(interior->message, std::string("two  spaces  inside"),
             "the interior double space is preserved: only the tail is trimmed");
}

void test_match_is_not_search() {
    const ladder::LogParser parser;
    const std::string prefixed = "junk [INFO] 2026-01-12T10:30:00 started";

    check(!parser.parse(prefixed).has_value(),
          "regex_match must consume the whole line, so a prefix fails it");
    const auto found = parser.search(prefixed);
    check(found.has_value(), "regex_search finds the pattern anywhere");
    check_eq(found->level, std::string("INFO"), "and reports the same groups");
    // why "s" and not "started": without an end anchor, the lazy group takes the shortest run
    // that lets the rest match -- one character. `regex_match` cannot do this, because it has to
    // consume the whole line before it can succeed.
    check_eq(found->message, std::string("s"),
             "an unanchored search with a lazy tail matches the minimum, not the maximum");
}

void test_group_zero_is_the_whole_match() {
    // Checked against a raw std::regex so the +1 rule is visible rather than implied.
    const std::regex pattern(std::string(ladder::kDefaultPattern), std::regex::ECMAScript);
    const std::string line = "[INFO] 2026-01-12T10:30:00 started";
    std::smatch match;

    check(std::regex_match(line, match, pattern), "the line matches");
    check_eq(match.size(), std::size_t{4}, "three groups plus match[0]");
    check_eq(match[0].str(), line, "match[0] is the entire match");
    check_eq(match[1].str(), std::string("INFO"), "match[1] is the first group, not match[0]");
    check_eq(match[3].str(), std::string("started"), "match[3] is the third group");
}

void test_the_pattern_is_compiled_once() {
    ladder::LogParser::compilations() = 0;
    const ladder::LogParser parser;  // one compile

    for (int index = 0; index < 1000; ++index) {
        static_cast<void>(parser.parse("[INFO] 2026-01-12T10:30:00 message"));
    }
    check_eq(ladder::LogParser::compilations(), 1,
             "1000 parses with one parser cost exactly one compile");

    // why the counter also watches copies: passing a LogParser by value recompiles on every
    // call, which is the same bug as constructing one inside the loop.
    const ladder::LogParser copy = parser;
    check_eq(ladder::LogParser::compilations(), 2, "a copy compiles again -- pass by reference");
    check(copy.parse("[INFO] 2026-01-12T10:30:00 message").has_value(), "the copy still works");
}

void test_invalid_patterns_are_reported_not_thrown() {
    check(!ladder::LogParser::compile("[unclosed").has_value(),
          "an unbalanced group is rejected, not thrown");
    check(!ladder::LogParser::compile("a{2,1}").has_value(),
          "an impossible repetition range is rejected too");
    check(ladder::LogParser::compile(ladder::kDefaultPattern).has_value(),
          "the default pattern compiles");

    bool threw = false;
    try {
        const ladder::LogParser will_throw("[unclosed");
    } catch (const std::regex_error&) {
        threw = true;
    }
    check(threw, "the throwing constructor throws where compile() would return nullopt");
}

void test_malformed_lines_are_rejected() {
    const ladder::LogParser parser;
    for (const std::string_view line : {"INFO 2026-01-12T10:30:00 no brackets",
                                        "[INFO] 2026-01-12 no time",
                                        "[INFO] 2026-01-12T10:30:00",
                                        "[123] 2026-01-12T10:30:00 numeric level", ""}) {
        check(!parser.parse(std::string(line)).has_value(),
              "a malformed line yields nullopt rather than a partial entry");
    }
}

void test_parsed_values_are_copies() {
    std::string line = "[ERROR] 2026-01-12T10:30:00 disk full";
    const ladder::LogParser parser;
    const auto entry = parser.parse(line);
    check(entry.has_value(), "the line parses");

    // why this matters: smatch holds iterators into `line`. If LogEntry stored sub-matches, this
    // mutation would change the "parsed" values -- or dangle outright if the buffer reallocated.
    line.assign("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx");
    check_eq(entry->level, std::string("ERROR"), "the level is an owned copy");
    check_eq(entry->message, std::string("disk full"), "so is the message");
}

void test_format_round_trips() {
    // A hand-rolled LCG keeps the generated corpus identical on every run.
    std::uint32_t state = 777;
    const auto next = [&state] {
        state = state * 1664525u + 1013904223u;
        return state >> 16;
    };

    const ladder::LogParser parser;
    int round_trip_failures = 0;
    for (int index = 0; index < 300; ++index) {
        ladder::LogEntry entry;
        entry.level = (next() % 2 == 0) ? "INFO" : "ERROR";
        entry.timestamp = "2026-01-12T10:30:00";
        entry.message = "message " + std::to_string(next() % 1000) + " with words";

        const auto reparsed = parser.parse(ladder::format(entry));
        if (!reparsed.has_value() || !(*reparsed == entry)) {
            ++round_trip_failures;
        }
    }
    check_eq(round_trip_failures, 0, "format then parse recovers every field exactly");
}

int run_tests() {
    test_parses_a_well_formed_line();
    test_trailing_spaces_are_stripped_interior_ones_are_not();
    test_match_is_not_search();
    test_group_zero_is_the_whole_match();
    test_the_pattern_is_compiled_once();
    test_invalid_patterns_are_reported_not_thrown();
    test_malformed_lines_are_rejected();
    test_parsed_values_are_copies();
    test_format_round_trips();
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

    const ladder::LogParser parser;
    const auto entry = parser.parse("[INFO] 2026-01-12T10:30:00 server started");
    std::printf("level=%s at=%s msg=%s\n", entry->level.c_str(), entry->timestamp.c_str(),
                entry->message.c_str());
    return status;
}
