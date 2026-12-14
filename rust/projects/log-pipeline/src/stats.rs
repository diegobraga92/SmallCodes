//! Counters shared by every thread, plus the abort flag.
//!
//! Two different memory orderings live here, and the difference is the lesson:
//!
//! * The counters are **`Relaxed`**. Nobody branches on an individual
//!   increment; only the final total matters, and every thread that reads the
//!   total does so after joining the writers. Paying for ordering on each
//!   increment would buy nothing.
//! * The abort flag is **`Release` on the store and `Acquire` on the load**.
//!   It *does* publish something: a thread that observes the flag must also
//!   observe the work counted before it, otherwise "stop early" would be
//!   followed by reading half-written state. `Relaxed` here would be a bug.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Live counters for one pipeline run.
#[derive(Debug, Default)]
pub struct Stats {
    pub lines_read: AtomicU64,
    pub lines_parsed: AtomicU64,
    pub lines_dropped: AtomicU64,
    pub records_written: AtomicU64,
    pub handler_panics: AtomicU64,
    aborted: AtomicBool,
}

impl Stats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn line_read(&self) {
        self.lines_read.fetch_add(1, Ordering::Relaxed);
    }

    pub fn line_parsed(&self) {
        self.lines_parsed.fetch_add(1, Ordering::Relaxed);
    }

    pub fn line_dropped(&self) {
        self.lines_dropped.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_written(&self) {
        self.records_written.fetch_add(1, Ordering::Relaxed);
    }

    pub fn handler_panicked(&self) {
        self.handler_panics.fetch_add(1, Ordering::Relaxed);
    }

    /// Asks every thread that checks the flag to stop soon.
    pub fn request_abort(&self) {
        self.aborted.store(true, Ordering::Release);
    }

    /// `Acquire` pairs with the `Release` store above: seeing `true` means the
    /// counters written before the request are visible too.
    pub fn is_aborted(&self) -> bool {
        self.aborted.load(Ordering::Acquire)
    }

    /// A consistent-enough copy for the report, taken after the threads joined.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            lines_read: self.lines_read.load(Ordering::Relaxed),
            lines_parsed: self.lines_parsed.load(Ordering::Relaxed),
            lines_dropped: self.lines_dropped.load(Ordering::Relaxed),
            records_written: self.records_written.load(Ordering::Relaxed),
            handler_panics: self.handler_panics.load(Ordering::Relaxed),
            aborted: self.is_aborted(),
        }
    }
}

/// A plain copy of [`Stats`] that can be formatted or moved into a report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Snapshot {
    pub lines_read: u64,
    pub lines_parsed: u64,
    pub lines_dropped: u64,
    pub records_written: u64,
    pub handler_panics: u64,
    pub aborted: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn relaxed_counters_add_up_across_threads() {
        let stats = Arc::new(Stats::new());
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let stats = Arc::clone(&stats);
                thread::spawn(move || {
                    for _ in 0..1000 {
                        stats.line_read();
                    }
                })
            })
            .collect();
        for handle in handles {
            handle.join().expect("worker");
        }
        assert_eq!(stats.snapshot().lines_read, 8000);
    }

    #[test]
    fn the_abort_flag_publishes_the_work_done_before_it() {
        let stats = Arc::new(Stats::new());
        let writer = {
            let stats = Arc::clone(&stats);
            thread::spawn(move || {
                for _ in 0..42 {
                    stats.line_parsed();
                }
                stats.request_abort();
            })
        };

        while !stats.is_aborted() {
            std::hint::spin_loop();
        }
        // Acquire/Release: the 42 increments happened-before the flag was seen.
        assert_eq!(stats.lines_parsed.load(Ordering::Relaxed), 42);

        writer.join().expect("writer");
        assert!(stats.snapshot().aborted);
    }

    #[test]
    fn a_fresh_snapshot_is_zeroed_and_clean() {
        let stats = Stats::new();
        assert_eq!(stats.snapshot(), Snapshot::default());
        stats.line_dropped();
        stats.record_written();
        stats.handler_panicked();
        let snapshot = stats.snapshot();
        assert_eq!(snapshot.lines_dropped, 1);
        assert_eq!(snapshot.records_written, 1);
        assert_eq!(snapshot.handler_panics, 1);
        assert_eq!(snapshot.lines_read, 0);
        assert!(!snapshot.aborted);
    }
}
