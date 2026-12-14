//! The summary report: what the run did, and the tail that proves it.
//!
//! Two file-handling decisions are made here, and both are worth copying:
//!
//! * **The report is written whole, or not at all.** It goes to a temporary file
//!   in the same directory and is then `rename`d into place. A reader either
//!   sees the previous report or the new one, never half of either — and a crash
//!   halfway through leaves the old file intact instead of a truncated one.
//! * **The blocking write runs on `spawn_blocking`.** The bytes go out through
//!   ordinary `std::fs`, which must not run on a reactor thread. One `await`
//!   moves it to the blocking pool and keeps the async runtime free.
//!
//! The format is one `key\tvalue` per line, then a marker line, then the tail as
//! TSV. It is deliberately boring and stable so `grep` and `awk` can read it.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::record::Record;
use crate::stats::Snapshot;

/// First line of every report, so a file is identifiable on its own.
pub const REPORT_HEADER: &str = "# log_pipeline report";

/// Marks the end of the counters and the start of the tail.
pub const TAIL_MARKER: &str = "--- tail (oldest first) ---";

/// Everything the run learned, ready to be formatted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub stats: Snapshot,
    pub tail: Vec<Record>,
    pub records_path: PathBuf,
    pub report_path: PathBuf,
}

impl Summary {
    /// The whole report as text: counters, then the tail.
    pub fn to_tsv(&self) -> String {
        let mut out = String::new();
        out.push_str(REPORT_HEADER);
        out.push('\n');
        out.push_str(&format!("lines_read\t{}\n", self.stats.lines_read));
        out.push_str(&format!("lines_parsed\t{}\n", self.stats.lines_parsed));
        out.push_str(&format!("lines_dropped\t{}\n", self.stats.lines_dropped));
        out.push_str(&format!(
            "records_written\t{}\n",
            self.stats.records_written
        ));
        out.push_str(&format!("handler_panics\t{}\n", self.stats.handler_panics));
        out.push_str(&format!("aborted\t{}\n", self.stats.aborted));
        out.push_str(&format!("records_file\t{}\n", self.records_path.display()));
        out.push_str(&format!("tail_length\t{}\n", self.tail.len()));
        out.push_str(TAIL_MARKER);
        out.push('\n');
        for record in &self.tail {
            out.push_str(&record.to_tsv());
            out.push('\n');
        }
        out
    }

    /// The counters in the order they appear in the report, for `main`'s
    /// one-line confirmation.
    pub fn counters(&self) -> [(&'static str, u64); 5] {
        [
            ("read", self.stats.lines_read),
            ("parsed", self.stats.lines_parsed),
            ("dropped", self.stats.lines_dropped),
            ("written", self.stats.records_written),
            ("panics", self.stats.handler_panics),
        ]
    }
}

/// Writes `text` to `path` through a temporary file and a rename.
///
/// The caller keeps the error if it fails; `path` is included in the message the
/// pipeline builds, so a missing directory names itself.
pub async fn write_report(path: PathBuf, text: String) -> io::Result<()> {
    tokio::task::spawn_blocking(move || write_atomically(&path, text.as_bytes()))
        .await
        .map_err(|join| io::Error::other(format!("the report task failed: {join}")))?
}

/// The blocking half of [`write_report`], kept separate so it is testable
/// without a runtime.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let directory = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("report"));
    // Same directory, so the rename is a rename and not a cross-device copy.
    let temporary = directory.join(format!(".{name}.tmp-{}", std::process::id()));

    {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }

    match fs::rename(&temporary, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            // A failed rename must not leave debris in the output directory.
            let _ = fs::remove_file(&temporary);
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Level;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "log_pipeline_report_{tag}_{}_{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn record(level: Level, target: &str, message: &str) -> Record {
        Record {
            level,
            target: target.to_owned(),
            message: message.to_owned(),
        }
    }

    fn summary() -> Summary {
        Summary {
            stats: Snapshot {
                lines_read: 3,
                lines_parsed: 2,
                lines_dropped: 1,
                records_written: 2,
                handler_panics: 0,
                aborted: false,
            },
            tail: vec![
                record(Level::Info, "app", "first"),
                record(Level::Warn, "db", "second"),
            ],
            records_path: PathBuf::from("/tmp/records.tsv"),
            report_path: PathBuf::from("/tmp/report.tsv"),
        }
    }

    #[test]
    fn the_report_lists_counters_then_the_tail_oldest_first() {
        let text = summary().to_tsv();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], REPORT_HEADER);
        assert_eq!(lines[1], "lines_read\t3");
        assert_eq!(lines[2], "lines_parsed\t2");
        assert_eq!(lines[3], "lines_dropped\t1");
        assert_eq!(lines[4], "records_written\t2");
        assert_eq!(lines[5], "handler_panics\t0");
        assert_eq!(lines[6], "aborted\tfalse");
        assert_eq!(lines[7], "records_file\t/tmp/records.tsv");
        assert_eq!(lines[8], "tail_length\t2");
        assert_eq!(lines[9], TAIL_MARKER);
        assert_eq!(lines[10], "INFO\tapp\tfirst");
        assert_eq!(lines[11], "WARN\tdb\tsecond");
        assert_eq!(lines.len(), 12, "nothing else, and no trailing blank line");
    }

    #[test]
    fn the_counters_helper_matches_the_report_order() {
        assert_eq!(
            summary().counters(),
            [
                ("read", 3),
                ("parsed", 2),
                ("dropped", 1),
                ("written", 2),
                ("panics", 0)
            ]
        );
    }

    #[tokio::test]
    async fn writing_a_report_replaces_the_old_one_and_leaves_no_temporary() {
        let dir = temp_dir("replace");
        let path = dir.join("report.tsv");

        write_atomically(&path, b"first\n").expect("first write");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "first\n");

        write_report(path.clone(), String::from("second\n"))
            .await
            .expect("second write");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "second\n");

        let entries: Vec<String> = std::fs::read_dir(&dir)
            .expect("list")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(entries, ["report.tsv"], "no temporary survived");
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[tokio::test]
    async fn a_missing_directory_fails_and_creates_nothing() {
        let dir = temp_dir("missing");
        let missing = dir.join("nested");
        let path = missing.join("report.tsv");

        let error = write_report(path, String::from("body\n"))
            .await
            .expect_err("no such directory");
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(!missing.exists(), "the writer must not create parents");
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}
