# 009 — Zero-copy CSV line parser

## Problem

Sum one line of comma-separated integers. The interesting constraint is the one the name
carries: no `Vec<String>`, so the parser has to work on borrowed slices and stop at the first
bad field. It is the warm-up for "parse a file too big to hold in memory".

## Interface

```rust
sum_csv_line(line: &str) -> Result<i64, CsvError>

enum CsvError { Parse(ParseIntError), Overflow }
```

## Why this design

1. **`split` + `try_fold`, no collection.** `line.split(',')` yields `&str` slices into the
   original buffer, so each field is parsed in place; `try_fold` stops at the first failure
   and threads one accumulator. The obvious alternative — `split(',').map(...).collect::<Vec<_>>()`
   then `sum()` — allocates a vector, walks the line twice, and cannot report *which* field
   failed without more bookkeeping.
2. **Two error variants, not one.** Bad data and arithmetic overflow need different fixes:
   the first is "report this line", the second is "this accumulator type is too narrow". The
   original returned `ParseIntError`, which made overflow a panic (debug) or a wrap (release)
   instead of a value.
3. **Empty fields are skipped, malformed ones are not.** `"1,,3"` and `"1,2,"` are what
   hand-edited config lines look like, so they sum to 4 and 3; `"1,x,3"` is an error. The
   distinction is in the doc comment because it is a policy, not an implementation detail.

## Complexity

| | |
|---|---|
| time | O(n) — one pass, `split` is lazy |
| space | O(1) — no per-field allocation, no intermediate collection |

## What breaks

- **Overflow.** `"9223372036854775807,1"` is two valid `i64`s whose sum is not one.
  `checked_add` turns it into `CsvError::Overflow`; `+` would answer differently in debug and
  release builds.
- **Quoted fields.** This is *not* CSV: `1,"2,3"` splits inside the quotes and fails. A real
  parser needs quote handling and doubled-quote escaping — a different item.
- **Whitespace inside a field.** `trim()` hides `"1 2"` → again a parse error, but `" 12 "`
  silently succeeds. That is intended (files are hand-edited) and worth stating.
- **Empty input.** `""` is `Ok(0)`, because an empty line has no fields. Callers that consider
  a blank line a data error must check for it before calling.
- **`i64` saturation on the caller side.** Nothing here prevents summing *lines* into an `i64`
  that overflows; that is the caller's `checked_add`, and the test above shows the shape.

## Follow-ups

1. **Line iterator** (`sum_csv<R: BufRead>(reader) -> impl Iterator<Item = Result<i64, CsvError>>`)
   so a file is processed without loading it, and errors carry the line number.
2. **Quoted fields** with `csv`-style escaping, which is where the "zero copy" claim gets hard
   and a proper state machine replaces `split`.
3. **Typed columns** (`sum_csv_line_as::<T: FromStr>`) so the same parser serves floats and
   timestamps, with `T::Err` folded into `CsvError`.

## Drills

[`W03`](../../README.md#w03--moves-copy-clone) in [§5](../../README.md#5-theory-drills).

## Provenance

The original was a nineteen-line `split`/`filter_map` pipeline with one test and a doc comment
claiming zero copies — accurate, but it returned `ParseIntError`, so overflow was a panic in
debug and a wrap in release. It now has a two-variant error type, `checked_add`, a `source()`
chain for the parse case, and five tests including the overflow boundary.
