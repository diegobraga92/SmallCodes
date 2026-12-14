# 026 — CSV parser

**Time:** 40 min · **Topics:** parsing, state machines, iterators, error types

## Problem

Implement `parse_csv(input: &str) -> Result<Vec<Vec<String>>, CsvError>` in
`src/lib.rs` with no dependencies.

Requirements:

- Fields are separated by `,`; rows by `\n` or `\r\n`.
- Quoted fields `"..."` may contain commas and newlines; `""` inside a quoted
  field is a literal `"`.
- A quote in the middle of an unquoted field is `CsvError::InvalidQuote`; an
  unclosed quote is `CsvError::UnterminatedQuote`; trailing characters after a
  closing quote (other than `,` or a newline) are
  `CsvError::UnexpectedCharacter(c)`.
- A trailing newline does not create an extra row; empty input yields no rows;
  a blank line yields one empty field; trailing/empty fields are preserved.

## Follow-ups

- How would you stream rows from a `BufRead` without allocating the whole file?
- What happens if field names are repeated or rows have mismatched widths?
- How would you extend this to write CSV back out with correct escaping?

## Run

```sh
cd "rust/practices/026 --- csv_parser"
cargo test --offline
```

## Reference

The reference implementation and its tests live in `solution/`; attempt the exercise before looking at them.
