//! Regex captures, named groups and explicit parse errors.

use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, PartialEq, Eq)]
pub struct LogLine {
    pub level: String,
    pub message: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    NoMatch,
    EmptyMessage,
}

static LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?P<level>[A-Z]+)\s+(?P<message>.+)$").expect("valid regex")
});

pub fn parse_line(line: &str) -> Result<LogLine, ParseError> {
    let captures = LINE.captures(line).ok_or(ParseError::NoMatch)?;
    let message = captures.name("message").unwrap().as_str().trim().to_owned();
    if message.is_empty() {
        return Err(ParseError::EmptyMessage);
    }
    Ok(LogLine {
        level: captures.name("level").unwrap().as_str().to_owned(),
        message,
    })
}

pub fn numbers(text: &str) -> Vec<i64> {
    let regex = Regex::new(r"-?\d+").expect("valid regex");
    regex.find_iter(text)
        .filter_map(|found| found.as_str().parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_captures_parse_a_line() {
        assert_eq!(
            parse_line("INFO  server started"),
            Ok(LogLine { level: "INFO".into(), message: "server started".into() })
        );
    }

    #[test]
    fn malformed_lines_are_errors() {
        assert_eq!(parse_line("INFO"), Err(ParseError::NoMatch));
        assert_eq!(parse_line("INFO   "), Err(ParseError::EmptyMessage));
    }

    #[test]
    fn extracts_numbers_in_order() {
        assert_eq!(numbers("x=-2 y=10"), vec![-2, 10]);
    }
}
