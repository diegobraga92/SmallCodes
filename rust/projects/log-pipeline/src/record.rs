//! The log record grammar and its errors.
//!
//! A line is `LEVEL target: message`. Parsing borrows from the input
//! ([`RawRecord`]) and only [`Record`] owns its strings, so the hot path copies
//! a message exactly once — into the queue.
//!
//! [`ParseError`] implements `Display` and `std::error::Error` by hand rather
//! than pulling in a crate: the exercise is about the pipeline, and an error
//! enum is a few lines of plumbing.

use std::fmt;
use std::str::FromStr;

/// Severity, ordered from least to most severe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    pub const ALL: [Level; 5] = [
        Level::Trace,
        Level::Debug,
        Level::Info,
        Level::Warn,
        Level::Error,
    ];

    /// Position in the ordering, useful for filters and for reports.
    pub fn rank(self) -> u8 {
        match self {
            Level::Trace => 0,
            Level::Debug => 1,
            Level::Info => 2,
            Level::Warn => 3,
            Level::Error => 4,
        }
    }

    /// The canonical spelling used in the input and in the output.
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Trace => "TRACE",
            Level::Debug => "DEBUG",
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
        }
    }

    /// Case-insensitive lookup, so `warn`, `Warn` and `WARN` all parse.
    pub fn from_token(token: &str) -> Option<Self> {
        match token.to_ascii_lowercase().as_str() {
            "trace" => Some(Level::Trace),
            "debug" => Some(Level::Debug),
            "info" => Some(Level::Info),
            "warn" | "warning" => Some(Level::Warn),
            "error" | "err" => Some(Level::Error),
            _ => None,
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for Level {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Level::from_token(text).ok_or_else(|| ParseError::UnknownLevel(text.to_owned()))
    }
}

/// A parsed line that still borrows from the caller's buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawRecord<'a> {
    pub level: Level,
    pub target: &'a str,
    pub message: &'a str,
}

/// A record that owns its data and can cross a thread boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub level: Level,
    pub target: String,
    pub message: String,
}

impl Record {
    /// One tab-separated line, without the trailing newline.
    ///
    /// Tabs separate the three fields, so a message that itself contains a tab
    /// would be ambiguous; the message is kept verbatim and the format is
    /// documented as "exactly three fields" instead of being escaped.
    pub fn to_tsv(&self) -> String {
        format!("{}\t{}\t{}", self.level.as_str(), self.target, self.message)
    }
}

impl From<RawRecord<'_>> for Record {
    fn from(raw: RawRecord<'_>) -> Self {
        Self {
            level: raw.level,
            target: raw.target.to_owned(),
            message: raw.message.to_owned(),
        }
    }
}

/// Why a line could not be understood.
///
/// A malformed line is not fatal: the pipeline counts it and keeps reading,
/// because a log file with one broken line is still worth ingesting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    UnknownLevel(String),
    MissingTarget,
    MissingMessage,
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Empty => formatter.write_str("empty log line"),
            ParseError::UnknownLevel(token) => write!(
                formatter,
                "unknown level {token:?} (expected trace, debug, info, warn or error)"
            ),
            ParseError::MissingTarget => {
                formatter.write_str("missing `target:` before the message")
            }
            ParseError::MissingMessage => formatter.write_str("missing message after `target:`"),
        }
    }
}

impl std::error::Error for ParseError {}

/// Parses `LEVEL target: message`, borrowing both strings from `line`.
///
/// Surrounding whitespace is ignored, the level is case-insensitive, and the
/// message keeps its internal spacing.
pub fn parse_line(line: &str) -> Result<RawRecord<'_>, ParseError> {
    let line = line.trim();
    if line.is_empty() {
        return Err(ParseError::Empty);
    }

    let (level_token, rest) = line
        .split_once(char::is_whitespace)
        .ok_or(ParseError::MissingTarget)?;
    let level = Level::from_token(level_token)
        .ok_or_else(|| ParseError::UnknownLevel(level_token.to_owned()))?;

    let (target, message) = rest
        .trim_start()
        .split_once(':')
        .ok_or(ParseError::MissingMessage)?;
    let target = target.trim();
    if target.is_empty() {
        return Err(ParseError::MissingTarget);
    }
    let message = message.trim();
    if message.is_empty() {
        return Err(ParseError::MissingMessage);
    }

    Ok(RawRecord {
        level,
        target,
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_well_formed_line() {
        let raw = parse_line("warn checkout: card declined").expect("valid line");
        assert_eq!(raw.level, Level::Warn);
        assert_eq!(raw.target, "checkout");
        assert_eq!(raw.message, "card declined");
    }

    #[test]
    fn the_level_is_case_insensitive_and_accepts_aliases() {
        assert_eq!(parse_line("ERROR db: boom").unwrap().level, Level::Error);
        assert_eq!(parse_line("err db: boom").unwrap().level, Level::Error);
        assert_eq!(parse_line("Warning db: slow").unwrap().level, Level::Warn);
        assert_eq!("info".parse::<Level>().unwrap(), Level::Info);
    }

    #[test]
    fn an_unknown_level_names_the_token() {
        let error = parse_line("VERBOSE app: too loud").expect_err("must fail");
        assert_eq!(error, ParseError::UnknownLevel("VERBOSE".into()));
        assert!(error.to_string().contains("VERBOSE"), "{error}");
    }

    #[test]
    fn an_empty_or_blank_line_is_rejected() {
        assert_eq!(parse_line(""), Err(ParseError::Empty));
        assert_eq!(parse_line("   \t "), Err(ParseError::Empty));
    }

    #[test]
    fn a_line_without_the_target_separator_is_rejected() {
        assert_eq!(
            parse_line("info app started"),
            Err(ParseError::MissingMessage)
        );
        assert_eq!(parse_line("info"), Err(ParseError::MissingTarget));
    }

    #[test]
    fn empty_target_or_message_is_rejected() {
        assert_eq!(parse_line("info : started"), Err(ParseError::MissingTarget));
        assert_eq!(parse_line("info app:   "), Err(ParseError::MissingMessage));
    }

    #[test]
    fn levels_order_from_trace_to_error() {
        let mut sorted = Level::ALL;
        sorted.sort();
        assert_eq!(
            sorted,
            Level::ALL,
            "the declaration order is the rank order"
        );
        assert!(Level::Info < Level::Warn);
        assert_eq!(Level::Error.rank(), 4);
        assert_eq!(Level::Error.to_string(), "ERROR");
    }

    #[test]
    fn a_record_owns_what_the_raw_record_borrowed() {
        let line = String::from("info api: ready");
        let record = {
            let raw = parse_line(&line).expect("valid line");
            Record::from(raw)
        };
        assert_eq!(record.target, "api");
        assert_eq!(record.to_tsv(), "INFO\tapi\tready");
    }
}
