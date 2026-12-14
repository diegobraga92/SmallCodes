//! RFC 4180-style CSV parsing without dependencies: quoted fields, escaped
//! quotes, embedded commas/newlines, and CRLF or LF row endings.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CsvError {
    UnterminatedQuote,
    InvalidQuote,
    UnexpectedCharacter(char),
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::UnterminatedQuote => write!(f, "unterminated quoted field"),
            CsvError::InvalidQuote => write!(f, "quote inside an unquoted field"),
            CsvError::UnexpectedCharacter(c) => {
                write!(f, "unexpected character {c:?} after closing quote")
            }
        }
    }
}

impl std::error::Error for CsvError {}

/// Parse CSV text into rows of fields.
///
/// Rules:
/// - Fields are separated by `,`; rows by `\n` or `\r\n`.
/// - A field may be wrapped in `"..."`; inside it, `""` is a literal quote and
///   commas/newlines are data.
/// - A newline still inside a quoted field does not end the row.
/// - A trailing newline does not create an extra empty row; an empty input has
///   no rows; a blank line is one row with one empty field.
pub fn parse_csv(input: &str) -> Result<Vec<Vec<String>>, CsvError> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut after_quote = false;
    let mut started_row = false;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                    after_quote = true;
                }
            } else {
                field.push(c);
            }
            continue;
        }

        if after_quote {
            match c {
                ',' => {
                    row.push(std::mem::take(&mut field));
                    after_quote = false;
                }
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                    after_quote = false;
                    started_row = false;
                }
                '\r' if chars.peek() == Some(&'\n') => {
                    chars.next();
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                    after_quote = false;
                    started_row = false;
                }
                other => return Err(CsvError::UnexpectedCharacter(other)),
            }
            continue;
        }

        match c {
            '"' if field.is_empty() => {
                in_quotes = true;
                started_row = true;
            }
            '"' => return Err(CsvError::InvalidQuote),
            ',' => {
                row.push(std::mem::take(&mut field));
                started_row = true;
            }
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                started_row = false;
            }
            '\r' if chars.peek() == Some(&'\n') => {
                chars.next();
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                started_row = false;
            }
            other => {
                field.push(other);
                started_row = true;
            }
        }
    }

    if in_quotes {
        return Err(CsvError::UnterminatedQuote);
    }
    if started_row {
        row.push(field);
        rows.push(row);
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(fields: &[&str]) -> Vec<String> {
        fields.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_simple_rows_and_unquoted_fields() {
        let parsed = parse_csv("a,b\nc,d").unwrap();
        assert_eq!(parsed, vec![row(&["a", "b"]), row(&["c", "d"])]);
    }

    #[test]
    fn trailing_newline_is_not_an_extra_row() {
        assert_eq!(parse_csv("a,b\n").unwrap(), vec![row(&["a", "b"])]);
        assert_eq!(parse_csv("a,b\r\n").unwrap(), vec![row(&["a", "b"])]);
        assert!(parse_csv("").unwrap().is_empty());
    }

    #[test]
    fn quoted_fields_keep_commas_and_escaped_quotes() {
        let parsed = parse_csv("\"hello, world\",2\n\"say \"\"hi\"\"\",3\n").unwrap();
        assert_eq!(
            parsed,
            vec![
                row(&["hello, world", "2"]),
                row(&["say \"hi\"", "3"])
            ]
        );
    }

    #[test]
    fn quoted_fields_can_span_lines() {
        let parsed = parse_csv("id,note\n1,\"line one\nline two\"\n").unwrap();
        assert_eq!(
            parsed,
            vec![row(&["id", "note"]), row(&["1", "line one\nline two"])]
        );
    }

    #[test]
    fn empty_fields_and_blank_lines_are_preserved() {
        assert_eq!(parse_csv("a,,c").unwrap(), vec![row(&["a", "", "c"])]);
        assert_eq!(parse_csv("a,").unwrap(), vec![row(&["a", ""])]);
        assert_eq!(parse_csv("\n").unwrap(), vec![row(&[""])]);
        assert_eq!(parse_csv("\"\",x").unwrap(), vec![row(&["", "x"])]);
    }

    #[test]
    fn reports_malformed_quoting() {
        assert_eq!(parse_csv("\"open"), Err(CsvError::UnterminatedQuote));
        assert_eq!(parse_csv("ab\"cd"), Err(CsvError::InvalidQuote));
        assert_eq!(
            parse_csv("\"x\"y,z"),
            Err(CsvError::UnexpectedCharacter('y'))
        );
    }
}