# 014 — Regex log parser

## Problem

Turn `[INFO] 2026-01-12T10:30:00 server started` into three fields, for millions of lines. The
pattern is the easy part; the five ways `std::regex` is misused in production code are not:
recompiling per line, `match` vs `search`, greedy capture, the `match[0]` off-by-one, and storing
sub-matches that point into the line you just freed.

## Interface

```cpp
struct LogEntry {                    // owns its fields
    std::string level, timestamp, message;
    friend bool operator==(const LogEntry&, const LogEntry&);
};

inline constexpr std::string_view kDefaultPattern =
    R"(\[([A-Za-z]+)\]\s+(\d{4}-\d{2}-\d{2}T\S+)\s+(\S.*?)\s*)";

class LogParser {
    explicit LogParser(std::string_view pattern = kDefaultPattern);  // throws regex_error
    static std::optional<LogParser> compile(std::string_view pattern);  // the checked form
    std::optional<LogEntry> parse(const std::string& line) const;   // whole-line match
    std::optional<LogEntry> search(const std::string& line) const;  // match anywhere
    static int& compilations() noexcept;                            // instrumentation
};

std::string format(const LogEntry&);    // canonical line, for round-trip tests
```

## Why this design

**The pattern is compiled in the constructor, and the class counts how often.** `std::regex`
construction parses and compiles the expression; `regex_match` on a pre-built pattern is cheap by
comparison. `test_the_pattern_is_compiled_once` parses 1000 lines and asserts
`compilations() == 1`. It then copies the parser and asserts the number goes to 2 — because
passing a `LogParser` by value recompiles on every call, which is the same bug wearing a
different hat.

**`parse` uses `regex_match`, `search` uses `regex_search`, and both exist to be contrasted.**
`regex_match` must consume the entire line; a prefix defeats it. `regex_search` finds a match
anywhere. Offering both makes the difference a test rather than a paragraph.

**The pattern is unanchored on purpose.** With `^...$`, `regex_search` would behave exactly like
`regex_match` — the anchors pin the match to the string boundaries. That is not a detail: it is
the reason "I added `^$` to be safe" silently breaks the substring path.

**The message group is lazy and the trailing run is absorbed by `\s*`.** `(\S.*?)\s*` captures the
message without trailing spaces, while an interior double space is preserved. The greedy
alternative `(.+)$` would carry the padding into the field, and every downstream comparison
(`entry.message == "disk full"`) would fail on log lines written by a formatter that pads.

**Sub-matches are copied into owned strings immediately.** `std::smatch` holds iterators into the
searched string; storing one is the lifetime bug of item 017 in a different costume. `LogEntry`
owns its fields, and `test_parsed_values_are_copies` overwrites the source line after parsing to
prove the entry does not change.

**Failing patterns are reportable, not fatal.** The constructor throws `std::regex_error` (as the
standard requires), and `compile()` wraps it in `std::optional` so a config-driven pattern can be
validated without exceptions at the call site. Both paths are tested.

## Complexity

| operation | cost | notes |
|---|---|---|
| `LogParser` construction | O(pattern) compile | once per parser, not per line |
| `parse` | O(line) backtracking | `std::regex` is not a DFA; pathological patterns can be worse |
| `search` | O(line) per starting offset in the worst case | |
| `compile` on a bad pattern | one exception construction | |

`std::regex` is roughly one to two orders of magnitude slower than a hand-written scanner for a
pattern this simple, and it allocates for `smatch`. It earns its place when the pattern is
configured at runtime; for a fixed log format, a hand-rolled scan of the four separators is both
faster and easier to reason about. The item tests correctness, not throughput — but the README

## What breaks

* **A `std::regex` built inside the loop.** Correct output, and thousands of compiles:
  `compilations() == 1000` instead of 1. Invisible without the counter, which is why the counter
  is part of the item.
* **`^...$` "for safety".** `search("junk [INFO] ...")` stops finding anything, because the
  anchors pin the match to the string boundaries — the two functions collapse into one.
* **A lazy group in an unanchored `search`.** `(\S.*?)\s*` matches a *single character* when
  nothing forces it to continue: `search` on `"junk [INFO] ... started"` reports the message
  `"s"`. Real behaviour, caught by an exact assertion and now documented: `regex_match` has to
  consume the line, so laziness there is bounded by the end of input.
* **A greedy message group.** `(.+)$` carries trailing spaces into `entry.message`; comparisons
  against the expected text then fail on padded lines only, which is the worst kind of bug —
  input-dependent and absent from the small test corpus.
* **`match[0]` used as the first group.** The level becomes the whole line and every other field
  shifts by one. `smatch::size() == groups + 1`, asserted in `test_group_zero_is_the_whole_match`.
* **Storing a `smatch`.** It refers to the searched string; once the line buffer is reused (a
  `getline` loop reuses one `std::string`) every stored match silently points at the *next*
  line's text. `LogEntry` copies, and the test overwrites the source to prove it.
* **An unchecked pattern from config.** `std::regex_error` escapes an initialisation path that
  has no handler, and the process terminates on a typo in a config file — `compile()` exists for
  that caller.

## Drills

* [`S04`](../../README.md#s04--container-choice-lab) — replace the regex with a hand-written
scanner (find `[`, find `]`, split on spaces) and compare against the regex version on the same
300 generated lines; the `format` round trip is the oracle. *
[`S05`](../../README.md#s05--string_view-tokenizer) — feed the parser a hostile pattern
(`(a+)+$`) on a 30-character line and time it; explain why `std::regex`'s backtracking makes
that quadratic, and what a DFA-based engine (RE2, `std::regex_constants::optimize` is not one)
would do instead. * Extend `LogEntry` with an optional structured field (`key=value` pairs after
the message) and decide whether the regex should grow or whether the message should be re-parsed
with item 017's `split`.

## Provenance

No seed snippet existed for this one — the ladder reserved the number as `action = "new"`, and the
repository contains no `std::regex` usage to retrofit. Ladder: `018`, tier T1, drills `S04`, `S05`.
Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).
