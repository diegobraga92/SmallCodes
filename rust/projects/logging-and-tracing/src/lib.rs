//! A small structured logger: levelled records kept behind a `Mutex` so many
//! threads can log safely, plus RAII *spans* that record an entry and an exit
//! around a block of work (the idea behind tracing spans, without the crate).

use std::sync::{Arc, Mutex};

/// Severity, ordered so `>= min` enables logging.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    fn tag(self) -> &'static str {
        match self {
            Level::Debug => "DEBUG",
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
        }
    }
}

/// A levelled, thread-safe logger.
pub struct Logger {
    min: Level,
    records: Mutex<Vec<String>>,
}

impl Logger {
    pub fn new(min: Level) -> Self {
        Logger {
            min,
            records: Mutex::new(Vec::new()),
        }
    }

    /// Record a message if `level >= self.min`.
    pub fn log(&self, level: Level, message: &str) {
        if level >= self.min {
            let line = format!("{} {message}", level.tag());
            self.records.lock().unwrap().push(line);
        }
    }

    /// Snapshot of everything recorded so far.
    pub fn records(&self) -> Vec<String> {
        self.records.lock().unwrap().clone()
    }

    /// Start a span: logs `span <name>`, and logs `end <name>` when the returned
    /// guard is dropped.
    pub fn span(self: &Arc<Self>, name: &str) -> SpanGuard {
        self.log(Level::Info, &format!("span {name}"));
        SpanGuard {
            logger: Arc::clone(self),
            name: name.to_string(),
        }
    }
}

/// Drop guard that closes a [`Logger::span`].
pub struct SpanGuard {
    logger: Arc<Logger>,
    name: String,
}

impl Drop for SpanGuard {
    fn drop(&mut self) {
        self.logger.log(Level::Info, &format!("end {}", self.name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn filters_below_threshold() {
        let logger = Logger::new(Level::Warn);
        logger.log(Level::Debug, "debug");
        logger.log(Level::Info, "info");
        logger.log(Level::Warn, "warn");
        logger.log(Level::Error, "error");
        assert_eq!(logger.records(), ["WARN warn", "ERROR error"]);
    }

    #[test]
    fn span_records_entry_and_exit() {
        let logger = Arc::new(Logger::new(Level::Info));
        {
            let _span = logger.span("request");
            logger.log(Level::Info, "inside");
        }
        assert_eq!(
            logger.records(),
            ["INFO span request", "INFO inside", "INFO end request"]
        );
    }

    #[test]
    fn logs_safely_from_many_threads() {
        let logger = Arc::new(Logger::new(Level::Info));
        let handles: Vec<_> = (0..4)
            .map(|t| {
                let logger = Arc::clone(&logger);
                thread::spawn(move || {
                    for i in 0..25 {
                        logger.log(Level::Info, &format!("t{t}-{i}"));
                    }
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
        assert_eq!(logger.records().len(), 100);
    }
}
