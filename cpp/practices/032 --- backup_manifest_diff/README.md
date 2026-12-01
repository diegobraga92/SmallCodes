# 032 · Backup manifest diff

A backup tool writes a manifest after every run: one line per file, path, size, content hash, mtime and
mode. Answering "what changed since yesterday?" is then a diff of two text files — which sounds like a
one-liner until the details bite: paths contain tabs and newlines, one side has no hash for a 40 GB ISO,
`touch(1)` rewrites every mtime without changing a byte, a file was renamed rather than deleted and
re-created, and the manifest with two million lines has to be compared in constant memory. This item is
the format (escaping, strict parsing, three error models) and the diff (two algorithms with different
memory profiles, five finding kinds, and an honest answer when the evidence is missing).

## Problem

- Text format, one record per line, five tab-separated fields: `path \t size \t hash \t mtime \t mode`.
  - `path` is percent-escaped: `%`, TAB (`%09`), LF (`%0a`) and CR (`%0d`) are escaped, and a literal
    `%41` in a filename is written `%2541`, so decoding is injective. `%00` is refused: a path with a NUL
    in it cannot be handed to the OS, so accepting it would only move the failure downstream.
  - `size` is unsigned decimal; `hash` is exactly 16 hex digits, all zeros meaning *not computed*;
    `mtime` is a signed 64-bit decimal (negative is legal and must survive); `mode` is an octal literal
    written with a leading `0` (`0644`, `04755`).
- `Manifest` sorts its entries and refuses a duplicate path. A duplicate means the backup recorded two
  states for one file, and silently picking either one is how a verifier lies.
- Three error models over the same parser, because the callers differ:
  - `parse_manifest(text)` — **throws** `ManifestError`, which carries a `ManifestReason` and a 1-based
    line number. For code whose recovery is the same for every failure.
  - `try_parse_entry(line)` — returns `std::optional<Entry>`. For the per-line hot path where "bad line"
    is an ordinary value. No line numbers, no reason: just no record.
  - `scan_manifest(text)` — returns `Result<std::vector<Entry>, ScanFailure>`: **every** problem in one
    pass *and* the records that were fine, so a report can say "147 files compared, 2 lines refused".
- Refusals are enum values, never message text: `missing_field`, `too_many_fields`, `empty_path`,
  `bad_escape`, `bad_size`, `bad_hash`, `bad_mtime`, `bad_mode`, `duplicate_path`.
- The diff produces `Change` values sorted by path: `added`, `removed`, `modified`, `metadata`, `moved`.
  A `modified` subsumes a changed mtime, and `metadata` means "same path, same content, different mtime
  and/or mode" — the `touch(1)` false positive, named instead of silently mixed in.
- Two algorithms, one classifier: `diff()` builds an index (O(n + m) memory, can pair renames) and
  `walk_sorted_diff()` merges two sorted ranges with two pointers (O(1) memory, cannot pair renames).
  `diff_sorted()` is the walk wrapped to return a vector, for callers who want it materialised.
- `DiffOptions` gates `compare_mtime`, `compare_mode` and `detect_moves`; `DiffStats` counts the kinds,
  plus `unverified` ("same path, nothing proved different, but a hash was missing") and
  `peak_entries_held`, so the memory claim is measured rather than asserted.
- No exception is ever thrown for a difference: "this file changed" is data, not an error.

## Interface

```cpp
namespace ladder {

struct Entry { std::string path; std::uint64_t size, hash; std::int64_t mtime_ns; std::uint32_t mode; };

enum class Field : std::uint32_t { none, size, content, mtime, mode };   // bitmask
using Fields = std::uint32_t;
bool has(Fields mask, Field f) noexcept;
std::string fields_name(Fields mask);                                   // "size,content"

enum class ManifestReason { missing_field, too_many_fields, empty_path, bad_escape, bad_size,
                            bad_hash, bad_mtime, bad_mode, duplicate_path };
const char* reason_name(ManifestReason reason) noexcept;

struct Diagnostic { ManifestReason reason; std::size_t line; std::string detail; };
class ManifestError : public std::runtime_error {           // what() for logs, reason() for policy
    ManifestReason reason() const noexcept;
    std::size_t    line()   const noexcept;
};

std::string encode_path(std::string_view path);
std::optional<std::string> decode_path(std::string_view encoded);       // nullopt on a broken escape
std::uint64_t content_hash(std::string_view bytes) noexcept;            // FNV-1a; 0 == not computed

std::optional<Entry>      try_parse_entry(std::string_view line);
Result<Entry, Diagnostic> parse_entry(std::string_view line, std::size_t line_no);

class Manifest {
public:
    Manifest() = default;
    explicit Manifest(std::vector<Entry> entries);           // sorts, throws on a duplicate path
    const std::vector<Entry>& entries() const noexcept;
    std::size_t   size()  const noexcept;
    bool          empty() const noexcept;
    const Entry*  find(std::string_view path) const noexcept;   // nullptr: absent, not an error
    std::uint64_t total_bytes() const noexcept;
};

std::string serialize_manifest(const Manifest& manifest);
Manifest    parse_manifest(std::string_view text);                              // throws
Result<std::vector<Entry>, ScanFailure> scan_manifest(std::string_view text);   // every problem

enum class ChangeKind { added, removed, modified, metadata, moved };
struct Change { ChangeKind kind; std::string path, moved_from; Fields changed, unknown; };

struct DiffOptions { bool compare_mtime{true}, compare_mode{true}, detect_moves{true}; };
struct DiffStats {
    std::size_t added, removed, modified, metadata, moved, unverified, peak_entries_held, comparisons;
    std::size_t changes() const noexcept;                    // the five counts, added up
};

std::vector<Change> diff(const Manifest& before, const Manifest& after,
                         DiffOptions = {}, DiffStats* = nullptr);
std::vector<Change> diff_sorted(std::span<const Entry> before, std::span<const Entry> after,
                                DiffOptions = {}, DiffStats* = nullptr);
DiffStats walk_sorted_diff(std::span<const Entry>, std::span<const Entry>, DiffOptions,
                           const std::function<void(const Change&)>& sink);

std::string describe(const Change& change);                  // "modified  a b (size,content)"
std::string summarize(const DiffStats& stats);               // "1 added, 2 modified, 3 unverified"

}  // namespace ladder
```

`Result<T, E>` is the twelve-line sum type from the error-model section: exactly two states, no exception
in the interface, and `if (result)` reads like the optional one.

## Why this design

1. **The escaping *is* the format.** A POSIX filename may contain a tab, a newline and a `%`; a
   tab-separated format that does not say so is a format that silently corrupts those names. So `%` is
   escaped *first* (`%41` in a filename is written `%2541`, or decoding would eat it), TAB/LF/CR become
   `%09`/`%0a`/`%0d`, bytes above `0x7f` are left alone (they are not delimiters), and `%00` is refused
   outright because a NUL-terminated OS call cannot honour it — better a `bad_escape` at parse time than a
   truncated path at restore time. `test_escaping_round_trips_hostile_paths` pushes `a\tb`, `a\nb`, `100%`,
   `%41`, `café` and `\xff\xfe` through encode→decode and requires the same bytes back.
2. **Field count is a correctness check, not pedantry.** `too_many_fields` means the *writer* put a raw
   tab in a path, i.e. its escaper is broken — the one bug that silently turns one file into two columns.
   `missing_field` means a truncated line. The demo's manifest text shows `var/log/a%09b.log` for exactly
   this reason, and `test_manifest_text_round_trips_byte_for_byte` proves the round trip never produces a
   sixth field.
3. **Parsing is hand-rolled, because the standard parsers throw and because `0648` is not 648.** `0648` is
   `bad_mode` — a mode is octal by definition, and `strtol(…, 8)` yielding 648 would quietly corrupt an
   ownership bit. So `detail::parse_u64`/`parse_i64` check every digit and the overflow themselves and
   return a bool; the hash must be exactly 16 hex digits (a 15-digit hash is a truncated write, not a small
   number); a negative mtime is accepted and survives the round trip (`\t-1\t`).
4. **Three error models, and the choice is quantitative.** Measured by the demo, 200 000 failing parses
   each, nanoseconds per failure: `std::optional` 535, `Result<T, E>` 675, `throw` + `catch` 18 024 —
   34× and 27×. The cost is the unwinder, not the parser, so the model is a *design* decision: a per-line
   hot path on malformed input (a fuzzer, a repair tool) pays it a million times, while `parse_manifest`
   pays it once and gets a message and a line number in exchange. Each model also answers a different
   question: the optional says *is this line a record?*, the `Result` says *which line, which reason*, and
   the batch says *what are all the problems, and which records were fine?* — the `ScanFailure` half is
   what lets a report say "1 good record kept, 3 problems" instead of dying on the first bad line.
5. **`hash == 0` means "not computed", and the diff treats it as such.** A 40 GB ISO can be listed without
   hashing it; the manifest then holds `0000000000000000`. Encoding "unknown" in the value (rather than
   omitting a field) keeps the record fixed-arity, and it lets the diff say the honest thing:
   `unverified` — same path, nothing proved different, but the evidence was missing. A verifier that maps
   that to "identical" is lying, and `test_unknown_hash_is_not_equality` pins all three cases: unknown on
   both sides (`unverified`), unknown on one side (`unverified`), different size (`modified`, because a
   different length is proof even without a hash). FNV-1a is the placeholder here; the diff never depends
   on *which* hash the backup tool uses, only on "equal means equal".
6. **A change is one value, not four bools.** `Fields` is a bitmask, so "metadata-only" is a mask test
   (`has(changed, Field::mtime) || has(changed, Field::mode)`), a report prints `(size,content)` from the
   same value, and `DiffStats` counts kinds that are already deduplicated: `modified` subsumes `metadata`,
   because a file whose content changed *and* whose mtime changed is one event, not two. Every test that
   counts findings counts them against `stats.changes()` as well, so a summary cannot drift from a list.
7. **A duplicate path is refused, in all three flavours.** Two records for one path mean the backup
   recorded two different states for one file; picking either one silently is how a verifier lies. So
   `Manifest` throws on construction, `parse_manifest` reports `duplicate_path` at the second line, and
   `scan_manifest` keeps the first occurrence, reports the later ones, and still returns the good records.
8. **Two algorithms, because the tradeoff is real and it should be measured, not asserted.** The demo
   diffs 100 000 against 100 000 files: the index diff holds 200 000 entries and takes 233 ms; the sorted
   walk holds **2** entries and takes 19 ms. Both find the same 100 000 changes. The walk is
   `std::merge`'s inner loop: one path comparison per step, emit, advance; the index diff is an
   `unordered_map` of the new side plus a `std::map` of rename candidates. `peak_entries_held` and
   `comparisons` are fields of `DiffStats` precisely so the claim is a number in the output — and note
   they count different events (the index one hash lookup per old path, the walk one comparison per step),
   which is why the walk shows *more* comparisons and still wins on memory: 150 000 path compares cost
   nothing next to 200 000 resident entries with pointers in a hash table.
9. **The walk cannot pair renames, and the code says so instead of pretending.** Rename pairing asks a
   global question — "is there exactly one candidate on the other side?" — and a global question needs a
   global index, which is the one thing the walk does not have. So it reports `removed` + `added`, which is
   what the index diff reports too whenever the pairing is ambiguous. That is not a limitation papered
   over; it is the same output, produced with O(1) memory, and `test_index_and_walk_agree_finding_for_finding`
   runs 200 randomised rounds (renames, duplicates, unknown hashes, metadata churn) and requires the two to
   agree finding for finding once `detect_moves=false` — 200 seeds, not one lucky example.
10. **Renames are paired only on unambiguous evidence.** One candidate on each side, same size, same *known*
    non-zero hash. Two identical files on each side is a coin flip, and a coin flip in a backup report is a
    lie with a 50% chance of being caught later; so the pairing is refused and both files appear as
    removed+added. The candidate index is `std::map<std::pair<size, hash>, std::vector<index>>`, which is
    also why unknown hashes can never pair (a 40 GB ISO renamed is indistinguishable from one deleted and
    one copied, and saying so is correct).
11. **Determinism is a test, not a hope.** Findings are sorted by path at the end of `diff()`, and the walk
    is sorted by construction, so two runs on the same manifests produce byte-identical reports —
    `test_reports_are_deterministic` checks it, and `test_report_text_is_stable` pins the exact text,
    including the fact that `describe()` routes paths through `encode_path()`: a file literally named
    `a<TAB>b<LF>c` prints as `a%09b%0ac`, so a hostile filename cannot forge a line in an operator's
    report or a `grep` hit in a log.
12. **The diff has no error path.** A malformed manifest is refused before the diff runs (`parse` then
    `diff`), so `diff` is total: it cannot throw, it has no `Result`, and a caller never has to answer "did
    this fail, or did a file change?" — the two answers come from two different functions. That is also why
    `Change` carries `unknown` rather than a status: *"I could not tell"* is a property of one comparison,
    not a failure of the run.
13. **Sorting is byte-wise, and the tests say so.** `std::string::operator<` is `memcmp`, not a locale
    collation; `%` sorts before `a` and TAB before `/`. Using `std::collate` here would make the manifest
    order depend on `LC_ALL`, which means two runs of the same backup could produce different files. The
    byte-order test asserts `%41 < a\tb < a/two < b/one` through `encode_path`, i.e. it pins the property
    the merge depends on, not the implementation that happens to provide it.

## Complexity

| operation | cost |
|---|---|
| `encode_path` | O(n) — one pass; `%`, TAB, LF, CR cost three bytes, everything else one |
| `decode_path` | O(n) — `nullopt` at the first broken escape, so the refusal is as cheap as the accept |
| `content_hash` | O(bytes), FNV-1a, no allocation, `noexcept` |
| `try_parse_entry` | O(line) — one pass, one allocation for `path`, no exception |
| `Manifest` construction | O(n log n) — one `sort`, one linear duplicate scan |
| `Manifest::find` | O(log n) — `lower_bound`, no allocation |
| `serialize_manifest` | O(total bytes) — one reserve, one append per record |
| `parse_manifest` | O(text) + O(n log n) — one line scan, then the `Manifest` sort |
| `scan_manifest` | O(text) + O(records) hash inserts; keeps **every** problem, so O(bad) diagnostics |
| `diff` (index) | O(n + m) time and **memory**: a hash map of the new side plus a `std::map` of the unpaired candidates (O(r log r) for r of them) |
| `walk_sorted_diff` | O(n + m) time, **O(1) memory** — two cursors, one reused `Change`, no allocation after warm-up |
| `diff_sorted` | the walk plus O(findings) to materialise them |
| `describe` / `summarize` | O(fields) / O(kinds) — `summarize(findings)` is O(findings) |
| report ordering | O(f log f) inside `diff`; free for the walk, which is already ordered |

## What breaks

| break | symptom | pinned by |
|---|---|---|
| A raw TAB in a path written into the record | one file becomes two columns and its size parses as a hash | `too_many_fields` in `test_bad_records_are_named_by_reason` |
| Escaping `%` last, or not at all | `%09` in a real filename decodes into a tab and two files collide | `test_escaping_round_trips_hostile_paths` (`%41` → `%2541`) |
| A bare `%` or `%zz` decoded to itself | the path silently means something else | `test_decode_refuses_broken_escapes` |
| Accepting `%00` | the OS call truncates the path; the restore writes to the wrong file | same test |
| `std::stoull`/`stol` for the numbers | throws inside a "no-throw" parser, and accepts `0x10`/`" 12"` in base 0 | hand-rolled `parse_u64`/`parse_i64` (`bad_size`, `bad_mtime`) |
| `strtol(text, 8)` for the mode | `0648` becomes 648: a different permission set, silently | the `bad_mode` case |
| A 15-digit hash accepted as a small number | a truncated write is read as a short hash and never matches | `bad_hash` requires exactly 16 digits |
| Comparing hashes with no sentinel for "not computed" | two unhashed files compare *equal* | `test_unknown_hash_is_not_equality` |
| Reporting an unknown hash as "identical" | a verifier asserts equality it never checked | `unverified` in `DiffStats`; the demo prints "(0 unverified)" and `big.iso`'s "[content unknown]" |
| Same size, no hash, reported as `modified` | a false positive on every unhashed pair | `unknown`, not `changed`, in `compare_entries` |
| `modified` not subsuming `metadata` | every content change with its mtime counts twice in the summary | `test_added_removed_modified_metadata` counts `changes()` against the list |
| `touch(1)` counted as a change | after a restore from tape, the whole archive looks modified | `test_options_gate_mtime_and_mode` |
| Pairing a rename by size alone | two same-size files swap names and the report invents a move | `test_renames_are_paired_only_when_unambiguous` |
| Pairing when both sides have two candidates | a coin flip, i.e. a 50% lie | same test |
| Expecting `walk_sorted_diff` to find moves | a silent wrong answer: two findings where the index reports one | documented in the function, exercised with `detect_moves=false` |
| Feeding an unsorted range to the walk | the merge skips entries without any error | `Manifest` sorts in its constructor; the walk takes `Manifest::entries()` |
| Materialising every change for a two-million-file archive | memory grows with the archive — the exact thing the walk exists to avoid | `test_walk_is_constant_memory` (peak 2), the demo's 100k comparison |
| Hash-order iteration leaking into the output | two runs of the same diff produce different reports, and every downstream diff becomes noise | `test_reports_are_deterministic`, `test_report_text_is_stable` |
| A path printed raw into a report | a filename containing `\n` forges a finding in an operator's report or a log grep | `test_report_text_is_stable`: `a\tb\nc` prints as `a%09b%0ac` |
| A duplicate path merged or last-wins | the manifest holds two states for one file and the diff silently believes one | `test_duplicate_paths_are_refused_everywhere` |
| Locale-dependent ordering | the manifest bytes depend on `LC_ALL`, so the same backup writes different files | byte-order assertions in `test_manifest_text_round_trips_byte_for_byte` |
| `scan_manifest` aborting on the first bad line | a repair tool can never see problems 2..n, so it fixes them one run at a time | `test_scan_reports_every_problem_not_just_the_first` |
| Line numbers counted by records instead of physical lines | the operator edits the wrong line, and the report blames an innocent one | `test_line_numbers_count_physical_lines` |
| Three parsers drifting apart | the optional accepts a line the batch rejects, and the tests never notice | `test_three_flavours_agree_on_the_same_input` drives all three over the same input |

## Drills

1. **Make the hash a real one.** Replace `content_hash`'s FNV-1a with the first 64 bits of SHA-256 (or
   BLAKE3) and keep the manifest format. The diff must not need a single edit — if it does, the diff was
   depending on the hash function rather than on "equal means equal". Keep `0` as "not computed".
2. **Add a `--since` filter to the demo.** Compare only entries whose `mtime_ns` is newer than a
   timestamp, in the *walk*, without materialising anything. Which findings disappear, and does
   `unverified` still make sense when the filter hides the other side?
3. **Diff three manifests.** `diff3(before, mid, after)`: classify each path as `added-now`,
   `added-then-removed`, `modified-twice`, `moved-twice`. Which invariant of the two-way diff breaks
   first, and what does `peak_entries_held` become?
4. **Detect moves with a size-only pass first.** Group by size, pair only when exactly one candidate on
   each side, then confirm with the hash. Measure how many hash comparisons the size pre-pass saves on a
   manifest where 90% of sizes are distinct — and show the case where it changes the answer (two files of
   the same size, one renamed, one edited).
5. **Make the walk interruptible.** Add a `std::stop_token` (or a `bool& cancel`) and a documented
   "findings emitted so far are still valid" guarantee. Why is that guarantee only easy to give for the
   walk and not for the index diff?
6. **Bound the batch scanner.** `scan_manifest` collects every problem; give it a `max_problems` and
   return the count that were *not* recorded. Which of the three error models now needs a fourth state,
   and what does the report print when it truncates?
7. **Restore from a manifest.** Given a manifest and a directory, list the files whose on-disk size or
   mtime disagree with the record — i.e. the same comparison with the OS as the "new" side. Which of the
   five finding kinds turn out to be meaningless in that direction?

## Provenance

Item 032 of the ladder. Skill S07 (data formats and diffing). Complements
[031 · Length-prefixed TCP framing](<../031 --- length_prefixed_tcp_framing>): 031 is about a stream that
must be cut into messages, 032 is about records that are already cut and must be compared — the shared
theme being that the format's edge cases (there: short reads; here: tabs in filenames) are the actual
problem, and the algorithm is the easy half. The library is single-file and header-style (`inline`,
`namespace ladder`) with a `--selftest` entry point, like the rest of the ladder.
