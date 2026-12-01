/// @file
/// A `key = value` config loader: parse, keep what is valid, report what is not, and never
/// throw.
///
/// What this item pins down:
///
/// * **Diagnostics are values with positions.** A malformed line produces an `Issue` carrying
///   a 1-based line number; the rest of the file still parses. A loader that gives up on the
///   first bad line cannot tell the user about the second one.
/// * **Heterogeneous lookup.** The map uses `std::less<>`, so `get(std::string_view)` finds a
///   `std::string` key without allocating a `std::string` per lookup.
/// * **Typed accessors return `optional`.** `get_int` failing is not the same as the key being
///   absent, and neither is a `0` fallback: the caller decides what a missing or malformed
///   value means.
/// * **Last assignment wins.** Overriding is the whole point of layered config, so a duplicate
///   key is not an error -- the later line simply replaces the earlier one.

#include <charconv>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

namespace ladder {

/// One malformed line, with a 1-based line number and a human-readable reason.
struct Issue {
    std::size_t line = 0;
    std::string message;

    friend bool operator==(const Issue&, const Issue&) = default;
};

/// Parsed `key = value` pairs.
class Config {
public:
    /// Parses `text`; malformed lines are appended to `issues` (when non-null) and skipped.
    ///
    /// Grammar, per line: optional whitespace, `key`, `=`, `value`, optional `# comment`.
    /// Blank lines and whole-line comments are ignored. A value may be wrapped in double
    /// quotes, which are stripped; the quotes do not protect `#`.
    static Config parse(std::string_view text, std::vector<Issue>* issues = nullptr);

    /// Whether `key` is present.
    [[nodiscard]] bool contains(std::string_view key) const { return values_.find(key) != values_.end(); }

    /// The raw value for `key`, if present.
    [[nodiscard]] std::optional<std::string_view> get(std::string_view key) const {
        if (const auto it = values_.find(key); it != values_.end()) {
            return std::string_view(it->second);
        }
        return std::nullopt;
    }

    /// The raw value for `key`, or `fallback`.
    [[nodiscard]] std::string_view get_or(std::string_view key, std::string_view fallback) const {
        const auto value = get(key);
        return value.has_value() ? *value : fallback;
    }

    /// `key` parsed as a decimal integer, or `nullopt` if absent or not an integer.
    [[nodiscard]] std::optional<std::int64_t> get_int(std::string_view key) const {
        const auto value = get(key);
        if (!value.has_value() || value->empty()) {
            return std::nullopt;
        }
        std::int64_t parsed = 0;
        const char* const first = value->data();
        const char* const last = first + value->size();
        const auto [end, error] = std::from_chars(first, last, parsed);
        // why the end check: from_chars stops at the first bad character and reports success
        // for the prefix, so "12abc" would otherwise parse as 12.
        if (error != std::errc{} || end != last) {
            return std::nullopt;
        }
        return parsed;
    }

    /// `key` as a boolean: `true`/`yes`/`on`/`1` or `false`/`no`/`off`/`0`, case-insensitive.
    [[nodiscard]] std::optional<bool> get_bool(std::string_view key) const {
        const auto value = get(key);
        if (!value.has_value()) {
            return std::nullopt;
        }
        for (const std::string_view truthy : {"true", "yes", "on", "1"}) {
            if (equals_ignore_case(*value, truthy)) {
                return true;
            }
        }
        for (const std::string_view falsy : {"false", "no", "off", "0"}) {
            if (equals_ignore_case(*value, falsy)) {
                return false;
            }
        }
        return std::nullopt;
    }

    /// Number of distinct keys.
    [[nodiscard]] std::size_t size() const { return values_.size(); }

private:
    static std::string_view trim(std::string_view text);
    static bool equals_ignore_case(std::string_view left, std::string_view right);

    // why the transparent comparator: `std::less<>` lets `find(std::string_view)` use the
    // stored `std::string` keys directly, with no temporary allocation per lookup.
    std::map<std::string, std::string, std::less<>> values_;
};

namespace {

constexpr bool is_space(char character) noexcept {
    return character == ' ' || character == '\t' || character == '\r' || character == '\n';
}

}  // namespace

std::string_view Config::trim(std::string_view text) {
    while (!text.empty() && is_space(text.front())) {
        text.remove_prefix(1);
    }
    while (!text.empty() && is_space(text.back())) {
        text.remove_suffix(1);
    }
    return text;
}

bool Config::equals_ignore_case(std::string_view left, std::string_view right) {
    if (left.size() != right.size()) {
        return false;
    }
    for (std::size_t index = 0; index < left.size(); ++index) {
        const char a = left[index] >= 'A' && left[index] <= 'Z'
                           ? static_cast<char>(left[index] - 'A' + 'a')
                           : left[index];
        if (a != right[index]) {
            return false;
        }
    }
    return true;
}

Config Config::parse(std::string_view text, std::vector<Issue>* issues) {
    Config config;
    std::size_t line_number = 0;
    std::size_t position = 0;

    // why `<=` and the explicit break: the final line has no trailing '\n', so a `<` loop would
    // silently drop it.
    while (position <= text.size()) {
        const std::size_t newline = text.find('\n', position);
        const std::size_t end = newline == std::string_view::npos ? text.size() : newline;
        std::string_view line = text.substr(position, end - position);
        ++line_number;

        // CRLF input: the '\r' is part of the line, not part of the value.
        if (!line.empty() && line.back() == '\r') {
            line.remove_suffix(1);
        }
        if (const std::size_t comment = line.find('#'); comment != std::string_view::npos) {
            line = line.substr(0, comment);
        }
        line = trim(line);

        if (!line.empty()) {
            const std::size_t equals = line.find('=');
            if (equals == std::string_view::npos) {
                if (issues != nullptr) {
                    issues->push_back(Issue{line_number, "expected 'key = value'"});
                }
            } else {
                const std::string_view key = trim(line.substr(0, equals));
                std::string_view value = trim(line.substr(equals + 1));
                if (value.size() >= 2 && value.front() == '"' && value.back() == '"') {
                    value = value.substr(1, value.size() - 2);
                }
                if (key.empty()) {
                    if (issues != nullptr) {
                        issues->push_back(Issue{line_number, "empty key"});
                    }
                } else {
                    config.values_[std::string(key)] = std::string(value);
                }
            }
        }

        if (newline == std::string_view::npos) {
            break;
        }
        position = newline + 1;
    }
    return config;
}

}  // namespace ladder

namespace {

int failures = 0;

/// Records a failed expectation without aborting the suite.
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

void test_parses_and_trims_both_sides() {
    const auto config = ladder::Config::parse("   key   =   value   \n");
    check_eq(config.size(), std::size_t{1}, "one key");
    check_eq(config.get("key").value_or("<missing>"), std::string_view("value"),
             "surrounding whitespace is not part of the value");
}

void test_ignores_blank_lines_and_comments() {
    const auto config = ladder::Config::parse(
        "# leading comment\n"
        "\n"
        "   \t \n"
        "  # indented comment\n"
        "host = localhost   # trailing comment\n");
    check_eq(config.size(), std::size_t{1}, "only the real assignment counts");
    check_eq(config.get("host").value_or("<missing>"), std::string_view("localhost"),
             "the trailing comment is not part of the value");
}

void test_last_assignment_wins() {
    std::vector<ladder::Issue> issues;
    const auto config = ladder::Config::parse("mode = debug\nmode = release\n", &issues);
    check_eq(config.size(), std::size_t{1}, "a duplicate key is one entry");
    check_eq(config.get("mode").value_or("<missing>"), std::string_view("release"),
             "the later assignment overrides the earlier one");
    check(issues.empty(), "overriding is not an error");
}

void test_malformed_lines_are_reported_with_one_based_line_numbers() {
    std::vector<ladder::Issue> issues;
    const auto config = ladder::Config::parse(
        "a = 1\n"
        "this line has no equals sign\n"
        "b = 2\n"
        "= 5\n",  // empty key
        &issues);
    check_eq(config.size(), std::size_t{2}, "the valid lines still parse");
    check_eq(issues.size(), std::size_t{2}, "both bad lines are reported");
    if (issues.size() == 2) {
        check_eq(issues[0].line, std::size_t{2}, "the first issue is on line 2");
        check_eq(issues[1].line, std::size_t{4}, "the second issue is on line 4");
        check_eq(issues[0].message, std::string("expected 'key = value'"), "issue 1 explains itself");
        check_eq(issues[1].message, std::string("empty key"), "issue 2 explains itself");
    }
    check_eq(config.get("b").value_or("<missing>"), std::string_view("2"),
             "parsing continued past the first error");
}

void test_surrounding_quotes_are_stripped() {
    const auto config = ladder::Config::parse("greeting = \"hello world\"\nempty = \"\"\n");
    check_eq(config.get("greeting").value_or("<missing>"), std::string_view("hello world"),
             "the quotes are removed");
    check_eq(config.get("empty").value_or("<missing>"), std::string_view(""),
             "an empty quoted value is an empty string, not a missing key");
}

void test_crlf_and_a_missing_final_newline() {
    const auto config = ladder::Config::parse("a = 1\r\nb = 2");
    check_eq(config.size(), std::size_t{2}, "both lines parse");
    check_eq(config.get("a").value_or("<missing>"), std::string_view("1"), "the CR is stripped");
    check_eq(config.get("b").value_or("<missing>"), std::string_view("2"),
             "the final line without a newline is not dropped");
}

void test_typed_accessors() {
    std::vector<ladder::Issue> issues;
    const auto config = ladder::Config::parse(
        "port = 8080\n"
        "retries = -3\n"
        "ratio = 12abc\n"
        "empty =\n"
        "debug = ON\n"
        "verbose = no\n"
        "maybe = perhaps\n"
        "zero = 0\n",
        &issues);
    check(issues.empty(), "all of these lines are well-formed");

    check_eq(config.get_int("port").value_or(-1), 8080, "a decimal integer parses");
    check_eq(config.get_int("retries").value_or(0), -3, "negatives parse");
    check_eq(config.get_int("zero").value_or(-1), 0, "zero is a real value, not 'missing'");
    check(!config.get_int("ratio").has_value(), "'12abc' is rejected, not read as 12");
    check(!config.get_int("empty").has_value(), "an empty value is not an integer");
    check(!config.get_int("absent").has_value(), "a missing key is not an integer");

    check(config.get_bool("debug").value_or(false), "'ON' is true, case-insensitively");
    check_eq(config.get_bool("verbose").value_or(true), false, "'no' is false");
    check(config.get_bool("zero") == std::optional<bool>{false}, "'0' is false");
    check(!config.get_bool("maybe").has_value(), "an unknown spelling is not a boolean");
    check(!config.get_bool("absent").has_value(), "a missing key is not a boolean");
}

void test_defaults_and_contains() {
    const auto config = ladder::Config::parse("name = api\n");
    check(config.contains("name"), "contains finds a present key");
    check(!config.contains("missing"), "contains rejects an absent key");
    check_eq(config.get_or("name", "fallback"), std::string_view("api"), "get_or prefers the value");
    check_eq(config.get_or("missing", "fallback"), std::string_view("fallback"),
             "get_or supplies the default");
    check(!config.get("missing").has_value(), "get reports absence");
}

int run_tests() {
    test_parses_and_trims_both_sides();
    test_ignores_blank_lines_and_comments();
    test_last_assignment_wins();
    test_malformed_lines_are_reported_with_one_based_line_numbers();
    test_surrounding_quotes_are_stripped();
    test_crlf_and_a_missing_final_newline();
    test_typed_accessors();
    test_defaults_and_contains();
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

    std::vector<ladder::Issue> issues;
    const auto config = ladder::Config::parse(
        "# demo\n"
        "host = localhost\n"
        "port = 8080\n"
        "debug = yes\n"
        "broken line\n",
        &issues);
    std::printf("keys: %zu, host=%s, port=%lld, debug=%d\n", config.size(),
                std::string(config.get_or("host", "?")).c_str(),
                static_cast<long long>(config.get_int("port").value_or(-1)),
                config.get_bool("debug").value_or(false) ? 1 : 0);
    for (const auto& issue : issues) {
        std::printf("line %zu: %s\n", issue.line, issue.message.c_str());
    }
    return status;
}
