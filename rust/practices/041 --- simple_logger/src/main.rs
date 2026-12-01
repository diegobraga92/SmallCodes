//! A levelled logger with a pluggable sink.
//!
//! The original printed every message at every level: the level existed, was
//! ordered, and was never consulted. Two changes make this a logger rather than a
//! `println!` wrapper:
//!
//! * a **maximum level** (`Logger::new(max)`), so `Verbose` can be compiled in and
//!   filtered out at runtime;
//! * an injectable **sink** (`with_writer`), because a logger whose only output is
//!   stdout can only be tested by capturing the test harness's own output.
//!
//! Writing takes a mutex, so lines from several threads do not interleave. That is
//! the whole "thread-safe" claim, and a test asserts it.

use std::fmt;
use std::io::{self, Write};
use std::sync::Mutex;

/// Severity, ordered from most to least urgent.
///
/// The `Ord` order is the filtering order: `level <= max` means "this message is
/// at least as urgent as the configured threshold".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Error = 1,
    Warning = 2,
    Log = 3,
    Verbose = 4,
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Error => "ERROR",
            Self::Warning => "WARN",
            Self::Log => "LOG",
            Self::Verbose => "VERBOSE",
        })
    }
}

/// A logger writing `[LEVEL] message` lines to one sink.
pub struct Logger {
    max: LogLevel,
    sink: Mutex<Box<dyn Write + Send>>,
}

impl Logger {
    /// A logger at `max` level, writing to stdout.
    pub fn new(max: LogLevel) -> Self {
        Self::with_writer(max, io::stdout())
    }

    /// A logger at `max` level writing to `writer` -- the testable constructor.
    pub fn with_writer(max: LogLevel, writer: impl Write + Send + 'static) -> Self {
        Self {
            max,
            sink: Mutex::new(Box::new(writer)),
        }
    }

    /// The configured threshold.
    pub fn max_level(&self) -> LogLevel {
        self.max
    }

    /// Whether a message at `level` would be written.
    ///
    /// Callers use this to skip *building* an expensive message: `log` takes a
    /// `Display`, so `format_args!` is free, but a message that allocates (a SQL
    /// pretty-print, a backtrace) should be guarded.
    pub fn enabled(&self, level: LogLevel) -> bool {
        level <= self.max
    }

    /// Writes one line, if `level` passes the filter.
    ///
    /// The `io::Result` is deliberately dropped: a logger must not fail the caller's
    /// operation, and there is nothing useful a call site could do about a closed
    /// sink. Real loggers count the failures and export them as a metric.
    pub fn log(&self, level: LogLevel, message: impl fmt::Display) {
        if !self.enabled(level) {
            return;
        }
        // why: the lock covers the whole `writeln!`, so two threads cannot
        // interleave halves of two lines. `println!` happens to do the same for
        // stdout, but a `Vec<u8>` sink or a file needs the mutex explicitly.
        let mut sink = self.sink.lock().unwrap_or_else(|error| error.into_inner());
        let _ = writeln!(sink, "[{level}] {message}");
    }
}

fn main() {
    let logger = Logger::new(LogLevel::Log);

    logger.log(LogLevel::Error, "something failed");
    logger.log(LogLevel::Warning, "this is a warning");
    logger.log(LogLevel::Log, format_args!("normal message, n = {}", 42));

    // Filtered out: the level exists, but the threshold is `Log`.
    logger.log(LogLevel::Verbose, "you will not see this");

    println!("verbose enabled: {}", logger.enabled(LogLevel::Verbose));
}

#[cfg(test)]
mod tests {
    use super::{LogLevel, Logger};
    use std::io::{self, Write};
    use std::sync::{Arc, Mutex};

    /// A sink the test can read back.
    #[derive(Clone, Default)]
    struct Capture(Arc<Mutex<Vec<u8>>>);

    impl Write for Capture {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Capture {
        fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).expect("utf-8")
        }
    }

    #[test]
    fn levels_are_ordered_from_urgent_to_chatty() {
        assert!(LogLevel::Error < LogLevel::Warning);
        assert!(LogLevel::Warning < LogLevel::Log);
        assert!(LogLevel::Log < LogLevel::Verbose);
    }

    #[test]
    fn levels_display_as_their_conventional_names() {
        assert_eq!(LogLevel::Error.to_string(), "ERROR");
        assert_eq!(LogLevel::Warning.to_string(), "WARN");
        assert_eq!(LogLevel::Log.to_string(), "LOG");
        assert_eq!(LogLevel::Verbose.to_string(), "VERBOSE");
    }

    #[test]
    fn messages_are_formatted_with_their_level() {
        let sink = Capture::default();
        let logger = Logger::with_writer(LogLevel::Verbose, sink.clone());

        logger.log(LogLevel::Error, "boom");
        logger.log(LogLevel::Verbose, format_args!("n = {}", 7));

        assert_eq!(sink.text(), "[ERROR] boom\n[VERBOSE] n = 7\n");
    }

    #[test]
    fn the_threshold_filters_the_chattier_levels() {
        let sink = Capture::default();
        let logger = Logger::with_writer(LogLevel::Warning, sink.clone());

        logger.log(LogLevel::Error, "kept");
        logger.log(LogLevel::Warning, "kept too");
        logger.log(LogLevel::Log, "dropped");
        logger.log(LogLevel::Verbose, "dropped too");

        assert_eq!(sink.text(), "[ERROR] kept\n[WARN] kept too\n");
        assert!(logger.enabled(LogLevel::Warning));
        assert!(!logger.enabled(LogLevel::Log));
        assert_eq!(logger.max_level(), LogLevel::Warning);
    }

    #[test]
    fn lines_from_several_threads_do_not_interleave() {
        let sink = Capture::default();
        let logger = Logger::with_writer(LogLevel::Verbose, sink.clone());
        // `&Logger` is `Copy`, so the spawned closures below can capture it with
        // `move` while the outer scope keeps using it.
        let logger = &logger;

        std::thread::scope(|scope| {
            for thread in 0..8 {
                scope.spawn(move || {
                    for message in 0..50 {
                        logger.log(
                            LogLevel::Log,
                            format_args!("t{thread} m{message} with a reasonably long tail"),
                        );
                    }
                });
            }
        });

        let text = sink.text();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 8 * 50);
        // Every line must be a complete record: a torn write would leave one that
        // does not start with the level marker.
        assert!(
            lines.iter().all(|line| line.starts_with("[LOG] t")),
            "{text}"
        );
    }
}
