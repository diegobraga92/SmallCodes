# 042 · Refactor a bad API

`std::vector<std::string> process(std::vector<std::string>)` and its replacement, in one file, with the tests
asserting the difference. Three changes: **ownership** (a view in, a value out), **naming** (a typed `Record`,
not a string to re-parse), and **error modelling** (a `Rejection` per bad row, `std::expected` only for a batch
that cannot be parsed at all).

## Problem

- The legacy signature takes its input **by value**: every call copies the batch, and the caller cannot hand
  over a slice without building a new vector. It returns `vector<string>`, so every consumer re-parses what the
  function already parsed. And it cannot report a bad line, so it drops it.
- The new API is `parse(std::span<const std::string_view>) -> std::expected<Report, ParseError>`:
  `Report{records, rejections}` where `Record{line, id, name, amount_cents}` has already been parsed and
  `Rejection{line, text, reason}` says what was refused and why.
- A malformed **data** row is a rejection and the batch continues: one bad row must not fail a thousand good
  ones. A malformed **header** (or an empty batch) is an error, because without a header nothing can be parsed.
- Every accepted and rejected row carries its input line index, so a caller can point at the file, not at a
  mystery.
- The legacy function stays in the file as the problem statement, and the tests run both on the same input.

## Interface

```cpp
enum class ParseError { missing_header, empty_input };
[[nodiscard]] constexpr std::string_view to_string(ParseError) noexcept;

struct Record    { std::size_t line; std::int64_t id; std::string name; std::int64_t amount_cents; };
struct Rejection { std::size_t line; std::string text; std::string_view reason; };
struct Report {
    std::vector<Record> records;
    std::vector<Rejection> rejections;
    [[nodiscard]] bool has_rejections() const noexcept;
};

[[nodiscard]] std::expected<Report, ParseError> parse(std::span<const std::string_view> lines);
[[nodiscard]] bool parse_int(std::string_view text, std::int64_t& out) noexcept;    // "123"
[[nodiscard]] bool parse_cents(std::string_view text, std::int64_t& out) noexcept;  // "12.50"

namespace legacy {
[[nodiscard]] std::vector<std::string> process(std::vector<std::string> lines);      // the problem
}
```

## Why this design

1. **A view in, a value out is the ownership statement.** `std::span<const std::string_view>` says "I read these
   and keep none of them", and it makes a sub-range free: the test parses `{header, first record}` out of a
   five-line batch without a copy. `std::vector<std::string>` by value says "I take your batch", which is a
   copy, and it cannot express a slice at all.
2. **Parsed once, typed once.** `Record::id` is an integer, `amount_cents` is an integer, and `name` owns its
   characters. The legacy version hands back the same `"1,alpha,12.50"` string, so every consumer parses it
   again — and each one is a fresh chance to read `12.50` as twelve yuan.
3. **Two failure kinds, two mechanisms, on purpose.** A whole-batch failure is rare, structural, and fatal →
   `std::expected`'s error. A per-row failure is common, local, and recoverable → a vector of rejections. Using
   one mechanism for both is how "the file has no header" ends up indistinguishable from "row 3 has two
   fields".
4. **A rejection carries three things.** The line index (where), the original text (what), and a reason (why).
   A `bool ok` carries none of them; a log line carries them for a human and none for a program. The test
   asserts all three fields, which is the difference between error *handling* and error *reporting*.
5. **The line index is on `Record` too.** "Rejected line 4" is useful; "accepted record with id 2" is not
   enough when a user is looking at a spreadsheet row. Two `size_t`s per record buy that.
6. **`amount_cents` is an integer and the format is strict.** Exactly two decimals, no sign, no exponent: the
   test feeds `99.999` and gets a rejection rather than a silently truncated 99.99. Money parsing is where
   "close enough" costs real money, and item 040 makes the same argument from the type's side.
7. **The rules did not change, and a test says so.** Both versions accept the same structural shape; the new
   one *also* refuses a bad amount, which the old one cannot notice because it never parses the amount. Stating
   that difference — rather than claiming "pure refactor" — is what keeps a refactor reviewable.
8. **The old function stays.** Deleting it would delete the evidence. Keeping it in the file next to the tests
   makes the comparison executable, and it is what a reviewer reads first.

## Complexity

| operation | legacy | refactored |
|---|---|---|
| call overhead | one copy of the whole batch | no copy: a span of views |
| per line | one `find`, one `find` — and the caller's parse later | two `find`s, an integer parse, a cents parse |
| memory | input copy + output copy | output only (`Record` owns its name) |
| failure information | none | per row: line, text, reason |
| error type | `vector` (empty on failure, indistinguishable from "no rows") | `std::expected` + rejections |

`Report::records.reserve(lines.size() - 1)` is the one allocation the parse makes up front; the rejections
vector only grows when there is something to reject, which on a clean batch is never.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Input by value | a 100 000-line batch is copied on every call, and a slice needs its own vector | `test_the_new_api_parses_a_slice_without_copying_it` |
| Returning unparsed strings | every consumer re-parses, and each one may disagree about `12.50` | `test_the_legacy_api_drops_rows_without_saying_so` (`out[0] == "1,alpha,12.50"`) |
| Dropping what does not parse | a record disappears and nothing anywhere says so | same test (3 of 5 lines survive, silently) versus `test_the_new_api_reports_every_rejection_…` (2 records + 2 rejections) |
| One failure mechanism for both kinds | "no header" looks exactly like "row 3 is malformed" | `test_a_structural_error_fails_the_batch` (`ParseError`), rejections for rows |
| A rejection without a position | a support ticket that says "the import failed" | `check_eq(report.rejections[0].line, 1, …)` and the `text` assertion |
| Lenient money parsing | `99.999` becomes 99.99 or 9999 silently | `test_the_new_api_reports_every_rejection_…` (rejected: "the amount is not money") |
| Claiming "pure refactor" while changing rules | the new API refuses rows the old one accepted, and nobody wrote that down | `test_both_versions_apply_the_same_rules` (2 vs 3, with the reason stated) |

## Drills

**D10 · Interfaces and contracts** (and **S07**, refactoring discipline). Take the drill's checklist and apply it
to the legacy signature line by line: what does the caller own before the call, during it, and after? What can
the function *not* say? Which of the six items (const-correctness, ownership, naming, error reporting,
exception safety, efficiency) does it fail? Then do the reverse exercise on `parse`: write down what each part
of the signature promises, and confirm every promise has a test in this file.

**S07 asks for the smallest change that fixes the most.** The diff here is three decisions — a span instead of a
vector, a `Report` instead of strings, `expected` plus rejections instead of silence — and no algorithm change.
Rewrite the legacy function yourself with only one of the three fixed, and predict which tests fail; that
exercise is the actual lesson about what each part of an interface buys.

## Provenance

No seed snippet of code: the manifest reserves `refreshers/18_solid.cpp` as the row's source, and the legacy
signature is the refactoring chapter's own example of an interface that violates almost everything it discusses.
Written for this item: the `Report`/`Record`/`Rejection` trio with line indices, the split between structural
errors and per-row rejections, the strict money format, and the tests that run both versions on one batch so the
argument is reproducible.

Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).
