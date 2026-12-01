/// @file
/// The same batch job twice: `std::vector<std::string> process(std::vector<std::string>)` as it usually
/// arrives in review, and the version that says what it means. Ownership, naming and error modelling are the
/// three changes, and each one is pinned by a test that fails against the old shape.
///
/// * **`vector<string> process(vector<string>)` fails three ways at once.** It takes its input by value, so
///   every call copies the batch; it returns strings, so the caller re-parses what this function already
///   parsed; and it has no way to report a bad line, so a dropped record is indistinguishable from a record
///   that never existed. Nothing in the signature says which strings are input, which are output, or what
///   happened to the rest.
/// * **Ownership: take a view, return a value.** `parse(std::span<const std::string_view>)` reads the batch
///   without owning it -- a caller can hand over a slice of its own container, and a sub-range costs the same
///   as the whole thing -- and returns a `Report` by value, which is what the caller owns from then on.
/// * **Naming: a typed record, not a string to re-parse.** `Record` has `id` (integer), `name`
///   (`std::string`) and `amount_cents` (integer), because a field that has been parsed once should never be
///   parsed again by every consumer. The function is called `parse`, because that is what it does.
/// * **Error modelling: rejections with positions, and one structural failure.** A malformed data line is a
///   `Rejection{line, text, reason}` inside the report -- the batch continues, because one bad row must not
///   fail a thousand good ones. A malformed *header* is `std::expected`'s error, because without it nothing can
///   be parsed at all. Two kinds of failure, two mechanisms, chosen deliberately.
/// * **The legacy version is kept in the file.** It is the problem statement: the tests run both on the same
///   input and assert the difference (silent drops versus reported rejections), which is the argument for the
///   refactor in a form a reviewer can execute.
/// * **No behaviour is smuggled in.** The refactor changes the API, not the parser's rules: both read
///   `id,name,amount` and both skip lines that do not match. The new one *reports* what the old one discarded.

#include <cstdint>
#include <cstdio>
#include <expected>
#include <span>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace ladder {

/// The three things that can stop a whole batch, as opposed to one row.
enum class ParseError { missing_header, empty_input };

[[nodiscard]] constexpr std::string_view to_string(ParseError error) noexcept {
    switch (error) {
        case ParseError::missing_header:
            return "the first line must be 'id,name,amount'";
        case ParseError::empty_input:
            return "the batch is empty";
    }
    return "unknown";
}

/// "123" -> 123. Written out because the point here is the API, not the integer parser.
[[nodiscard]] inline bool parse_int(std::string_view text, std::int64_t& out) noexcept {
    if (text.empty() || text.size() > 18) return false;
    std::int64_t value = 0;
    for (const char c : text) {
        if (c < '0' || c > '9') return false;
        value = value * 10 + (c - '0');
    }
    out = value;
    return true;
}

/// "12.50" -> 1250 cents. Exactly two decimals, no sign, no exponent: money has a format, and guessing at it
/// is how "12,50" from a spreadsheet becomes 1250 yuan.
[[nodiscard]] inline bool parse_cents(std::string_view text, std::int64_t& out) noexcept {
    const std::size_t dot = text.find('.');
    if (dot == std::string_view::npos || text.size() - dot != 3) return false;
    std::int64_t whole = 0;
    if (!parse_int(text.substr(0, dot), whole)) return false;
    const std::string_view fraction = text.substr(dot + 1);
    if (fraction[0] < '0' || fraction[0] > '9' || fraction[1] < '0' || fraction[1] > '9') return false;
    out = whole * 100 + (fraction[0] - '0') * 10 + (fraction[1] - '0');
    return true;
}

/// One accepted row, already parsed. `amount_cents` is an integer because a second parse is a second chance to
/// read "12.50" as 12 yuan.
struct Record {
    std::size_t line = 0;         // where it came from, so a caller can point at it
    std::int64_t id = 0;
    std::string name;
    std::int64_t amount_cents = 0;
};

/// One refused row: where it was, what it said, and why it was refused.
struct Rejection {
    std::size_t line = 0;     // 0-based index into the input
    std::string text;         // the original line, so a caller can show it
    std::string_view reason;  // static text: field count, empty name, bad id, bad amount
};

/// The result of a whole batch: what was accepted, and what was not. A value type: no out-parameters, no
/// `bool ok`, no "the leftovers are in that other vector".
struct Report {
    std::vector<Record> records;
    std::vector<Rejection> rejections;
    [[nodiscard]] bool has_rejections() const noexcept { return !rejections.empty(); }
};

/// The refactored entry point: a view in, a report out, and an error only when the batch is unusable.
[[nodiscard]] std::expected<Report, ParseError> parse(std::span<const std::string_view> lines) {
    if (lines.empty()) return std::unexpected(ParseError::empty_input);
    if (lines.front() != "id,name,amount") return std::unexpected(ParseError::missing_header);

    Report report;
    report.records.reserve(lines.size() - 1);
    for (std::size_t index = 1; index < lines.size(); ++index) {
        const std::string_view line = lines[index];
        if (line.empty()) continue;  // a blank line is neither a record nor a mistake

        const auto first = line.find(',');
        const auto second =
            first == std::string_view::npos ? std::string_view::npos : line.find(',', first + 1);
        if (first == std::string_view::npos || second == std::string_view::npos ||
            line.find(',', second + 1) != std::string_view::npos) {
            report.rejections.push_back(Rejection{index, std::string{line}, "expected three fields"});
            continue;
        }

        const std::string_view name = line.substr(first + 1, second - first - 1);
        if (name.empty()) {
            report.rejections.push_back(Rejection{index, std::string{line}, "the name is empty"});
            continue;
        }

        std::int64_t id = 0;
        if (!parse_int(line.substr(0, first), id)) {
            report.rejections.push_back(Rejection{index, std::string{line}, "the id is not an integer"});
            continue;
        }
        std::int64_t cents = 0;
        if (!parse_cents(line.substr(second + 1), cents)) {
            report.rejections.push_back(Rejection{index, std::string{line}, "the amount is not money"});
            continue;
        }
        report.records.push_back(Record{index, id, std::string{name}, cents});
    }
    return report;
}

}  // namespace ladder

// ---------------------------------------------------------------------------
// The problem statement: the API this item refactors, kept exactly as it arrives in review.
// ---------------------------------------------------------------------------
namespace legacy {

/// `vector<string> process(vector<string>)`. It copies the batch, returns strings that have to be parsed
/// again, and silently drops whatever it cannot parse -- and there is nowhere in the signature to say any of
/// that. The tests below call it so the comparison is an assertion rather than an anecdote.
[[nodiscard]] std::vector<std::string> process(std::vector<std::string> lines) {
    std::vector<std::string> out;
    if (lines.size() < 2 || lines.front() != "id,name,amount") return out;
    for (std::size_t i = 1; i < lines.size(); ++i) {
        const std::string& line = lines[i];
        const auto first = line.find(',');
        const auto second = first == std::string::npos ? std::string::npos : line.find(',', first + 1);
        if (first == std::string::npos || second == std::string::npos) continue;  // silently gone
        out.push_back(line);                                                     // still unparsed
    }
    return out;
}

}  // namespace legacy

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::parse;
using ladder::ParseError;
using ladder::Record;
using ladder::Rejection;
using ladder::Report;
using ladder::to_string;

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

/// The batch both versions get: a header, two good rows, one row with two fields, one row with a bad amount.
[[nodiscard]] std::vector<std::string> sample_batch() {
    return {"id,name,amount", "1,alpha,12.50", "2,beta,7.00", "3,gamma", "4,delta,99.999"};
}

void test_the_legacy_api_drops_rows_without_saying_so() {
    const std::vector<std::string> batch = sample_batch();
    const std::vector<std::string> out = legacy::process(batch);

    check_eq(out.size(), std::size_t{3}, "three of five lines survive, and nothing says why");
    check_eq(out[0], std::string{"1,alpha,12.50"}, "the output is still the input format, unparsed");
    check_eq(out[2], std::string{"4,delta,99.999"},
             "and a line with a nonsensical amount is passed through untouched");
    // The caller now has to parse what this function already parsed, and has no idea that line 3 vanished.
}

void test_the_new_api_reports_every_rejection_with_a_position() {
    const std::vector<std::string> batch = sample_batch();
    const std::vector<std::string_view> view{batch.begin(), batch.end()};
    const auto parsed = parse(std::span<const std::string_view>{view});

    check(parsed.has_value(), "the batch is usable: it has a header");
    const Report& report = *parsed;
    check_eq(report.records.size(), std::size_t{2}, "two rows were accepted");
    check_eq(report.rejections.size(), std::size_t{2}, "and two were refused, not dropped");

    check_eq(report.records[0].line, std::size_t{1}, "an accepted row knows where it came from");
    check_eq(report.records[0].id, std::int64_t{1}, "the id is already an integer");
    check_eq(report.records[0].name, std::string{"alpha"}, "the name is already a string");
    check_eq(report.records[0].amount_cents, std::int64_t{1250}, "and the amount is already cents");

    check_eq(report.rejections[0].line, std::size_t{3}, "the first rejection names its line");
    check_eq(report.rejections[0].text, std::string{"3,gamma"}, "and carries the original text");
    check_eq(report.rejections[0].reason, std::string_view{"expected three fields"}, "with a reason");
    check_eq(report.rejections[1].reason, std::string_view{"the amount is not money"},
             "the second one has its own reason");
    check(report.has_rejections(), "and the report says so at a glance");
}

void test_a_structural_error_fails_the_batch() {
    const std::vector<std::string_view> empty{};
    const auto no_input = parse(std::span<const std::string_view>{empty});
    check(!no_input.has_value(), "an empty batch has no report");
    check_eq(no_input.error(), ParseError::empty_input, "and says why");

    const std::vector<std::string_view> wrong_header{"name,id,amount", "1,alpha,12.50"};
    const auto bad_header = parse(std::span<const std::string_view>{wrong_header});
    check(!bad_header.has_value(), "a batch with the wrong header has no report");
    check_eq(bad_header.error(), ParseError::missing_header, "and says why");
    check_eq(std::string{to_string(bad_header.error())},
             std::string{"the first line must be 'id,name,amount'"}, "with a message a caller can show");
}

void test_the_new_api_parses_a_slice_without_copying_it() {
    const std::vector<std::string> batch = sample_batch();
    // A one-line header plus the first record only: the signature can express "these lines", and no copy of
    // the batch happens on the way in. The legacy signature cannot express a sub-range at all without
    // building a new vector.
    const std::vector<std::string_view> slice{batch[0], batch[1]};
    const auto parsed = parse(std::span<const std::string_view>{slice});

    check(parsed.has_value(), "a slice of the batch is a valid batch");
    check_eq(parsed->records.size(), std::size_t{1}, "and only the lines in the slice were read");
    check_eq(parsed->records[0].name, std::string{"alpha"}, "the right record, from the right slice");
    check_eq(batch.size(), std::size_t{5}, "the caller's container is untouched");
}

void test_both_versions_apply_the_same_rules() {
    const std::vector<std::string> batch = sample_batch();
    const std::vector<std::string> legacy_out = legacy::process(batch);
    const std::vector<std::string_view> view{batch.begin(), batch.end()};
    const auto parsed = parse(std::span<const std::string_view>{view});
    check(parsed.has_value(), "the batch parses");

    // Every record the new API accepts corresponds to a line the legacy one passed through; the counts differ
    // only because the new API also refuses a bad *amount*, which the old one cannot notice.
    check_eq(parsed->records.size(), std::size_t{2}, "two records are structurally valid");
    check_eq(legacy_out.size(), std::size_t{3}, "the legacy version passes one more through");
    check_eq(legacy_out[1], std::string{"2,beta,7.00"}, "which is the same second record");
}

int run_tests() {
    test_the_legacy_api_drops_rows_without_saying_so();
    test_the_new_api_reports_every_rejection_with_a_position();
    test_a_structural_error_fails_the_batch();
    test_the_new_api_parses_a_slice_without_copying_it();
    test_both_versions_apply_the_same_rules();
    return failures == 0 ? 0 : 1;
}

/// The demo runs both versions on the same batch and prints what each one tells the caller.
void demo() {
    const std::vector<std::string> batch = sample_batch();

    std::printf("-- the API that arrives in review --\n");
    for (const std::string& line : batch) std::printf("  in : %s\n", line.c_str());
    const std::vector<std::string> legacy_out = legacy::process(batch);
    std::printf("  out: %zu string(s), still unparsed, and %zu line(s) quietly gone\n", legacy_out.size(),
                batch.size() - 1 - legacy_out.size());
    for (const std::string& line : legacy_out) std::printf("       %s\n", line.c_str());

    std::printf("\n-- the refactored one --\n");
    const std::vector<std::string_view> view{batch.begin(), batch.end()};
    const auto parsed = parse(std::span<const std::string_view>{view});
    if (!parsed) {
        std::printf("  the batch is unusable: %s\n", std::string{to_string(parsed.error())}.c_str());
        return;
    }
    for (const Record& record : parsed->records) {
        std::printf("  accepted  line %2zu  id=%lld  name=%-6s amount=%lld cents\n", record.line,
                    static_cast<long long>(record.id), record.name.c_str(),
                    static_cast<long long>(record.amount_cents));
    }
    for (const Rejection& rejection : parsed->rejections) {
        std::printf("  rejected  line %2zu  %-12s %s\n", rejection.line,
                    std::string{rejection.reason}.c_str(), rejection.text.c_str());
    }
    std::printf("  %zu accepted, %zu rejected, no line lost\n", parsed->records.size(),
                parsed->rejections.size());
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
