# 045 · Parallel file scanner with error aggregation

Many files, one report: every record found, every bad line explained with a file and a line number, and the same
report for 1 worker as for 64.

## Problem

- `scan(sources, workers) -> ScanReport` over a `Vec<Source>` (name + body, in memory so tests are deterministic).
- Records parse `key=value` with an integer value; blank lines and `#` comments are skipped.
- A bad line produces a `ScanError { file, line, message }` — the scan **continues**.
- Both `records` and `errors` come back sorted by `(file, line)`, so the report is schedule-independent.
- `workers == 0` runs serially; more workers than files is clamped.

## Interface

```rust
pub struct Source { pub name: String, pub body: String }
pub struct Record { pub file: String, pub line: usize, pub key: String, pub value: u64 }
pub struct ScanError { pub file: String, pub line: usize, pub message: String }
pub struct ScanReport { pub records: Vec<Record>, pub errors: Vec<ScanError>,
                        pub files: usize, pub bytes: usize }

pub fn scan(sources: Vec<Source>, workers: usize) -> ScanReport;
```

## Why this design

1. **Errors are part of the result, not an early return.** `Vec<Result<Record, Error>>` or
   `collect::<Result<Vec<_>, _>>()` both discard the good data the moment one line is malformed. A scanner runs over
   a tree that is changing underneath it; "9 997 files parsed, 3 failed, here are the 3" is the only useful output.
   `ScanReport` makes both halves first-class and impossible to forget.
2. **The merge is where determinism lives.** Workers pull file indices from a shared queue, so completion order is
   nondeterministic by construction. Records and errors carry `(file, line)` and are sorted after the join, which is
   why `the_report_is_identical_for_any_worker_count` can compare whole `ScanReport`s for 1, 2, 3, 8 and 64 workers.
   Without that sort, the same tree would produce differently-ordered reports on every run.
3. **Indexed slots, not a channel.** Each file owns a `Mutex<(Vec<Record>, Vec<ScanError>)>` slot, so a worker writes
   into its own file's slot and there is no shared collector lock and no `Send + 'static` on the parser. This is item
   032's `map_many` shape at the level of whole files, and it is the reason the parser can borrow from `sources`.
4. **The queue lock is dropped before parsing.** `let next = queue.lock()…pop_front();` ends the guard at the
   semicolon. Holding it across `scan_one` would serialise the whole scan while looking parallel — the classic bug
   that shows up as "eight threads, one core busy".
5. **Sources are in memory on purpose.** A filesystem walk makes a test depend on the machine it runs on (`target/`,
   permissions, symlinks) and a wall clock. The parse rule is real, so the error paths (`split_once` failure, `parse`
   failure) are the ones a real scanner meets. The alternative — temp dirs and `TempDir` guards — tests the OS, not
   the scanner.
6. **The error type is ordered.** Deriving `Ord` on `ScanError` is what lets `sort()` do the right thing without a
   custom comparator, and it keeps file, line and message together as one unit of aggregation.
7. **Clamping instead of panicking.** `workers = 0` and `workers > files` are configuration mistakes with obvious
   interpretations, so they are clamped; the file count is the natural ceiling because extra threads would find an
   empty queue immediately.

## Complexity

| operation | time | space |
|---|---|---|
| parsing | O(bytes) — one pass per file | O(records + errors) |
| the same, parallel | O(bytes / workers) wall clock, if parsing dominates | — |
| merge | O(r log r + e log e) — the two sorts | O(r + e) |
| total | O(bytes + (r + e) log(r + e)) | O(files + r + e) |

The sorts are the price of determinism. For a 10 000-file tree the sort is a rounding error next to reading the
files; for a tiny tree it is the dominant cost, which is accepted deliberately (a deterministic report is worth more
than 50 µs).

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Early-return on the first parse error | one bad line discards the whole tree's data | `a_bad_line_becomes_an_error_and_the_rest_still_scans` |
| Appending to a shared `Vec` in completion order | the report order changes run to run; diffs are noise | `the_report_is_identical_for_any_worker_count` |
| Holding the queue lock while parsing | eight threads, one core busy, no speedup | the design: guard ends at the semicolon |
| Errors without file/line | "invalid number" is a support ticket, not a diagnostic | `records_carry_file_and_line`, `errors_are_ordered_by_file_then_line` |
| Deduplicating keys across files | silent data loss when two files legitimately set the same key | `the_same_key_in_two_files_is_reported_twice` |
| Panicking on `workers = 0` | a config value takes the process down | `zero_workers_runs_serially` |
| Sharing one slot for all files | results interleave and lines get attributed to the wrong file | `every_file_is_visited_exactly_once` |
| Counting files by `records` | a file with no records vanishes from the totals | `an_empty_tree_and_an_empty_file_are_both_fine` |

## Follow-ups

- **Streaming instead of collecting**: a bounded channel to a writer thread so a million-file scan does not hold
  every record in memory — item 030's queue with item 028's memory discipline.
- **A real filesystem walk**: `read_dir` recursion with symlink-loop protection and a depth limit, where the failure
  modes move from "bad line" to "permission denied" and "file vanished between read and read".
- **Progress reporting**: an `AtomicUsize` of completed files plus item 037's counters, so a long scan is observable
  while it runs — the piece every real scanner ships and every exercise forgets.

## Drills

**D13 · Error types and aggregation.** Exercise: change `scan` to stop at the first error and watch three tests fail;
then count how much data the early-return version would have discarded in `every_file_is_visited_exactly_once`
(1 000 records). Then add a `max_errors: usize` budget that aborts the scan once exceeded, and decide what the report
should say about the files that were never read.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The C++ counterpart of this
number is a `std::filesystem` + thread-pool scanner; this version replaces the filesystem with in-memory sources so
the tests are deterministic, and replaces the thread pool with item 032's scoped `thread::scope`. Written for this
item: the `ScanReport` split of records and errors, the indexed slots, the merge sort, and the eight tests.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
