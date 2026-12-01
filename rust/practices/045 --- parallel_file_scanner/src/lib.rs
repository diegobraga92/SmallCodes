//! A parallel scanner that keeps going when a file is broken, and re-establishes order at the merge step.
//!
//! * **One bad file must not abort the scan.** A scanner's job is to report on a tree that is *being written while it
//!   is read*: files appear, disappear, are half-written, or contain a line that does not parse. `scan` returns
//!   `records` **and** `errors`, so a run over 10 000 files with 3 broken ones still produces 9 997 files' worth of
//!   data plus three actionable messages. The alternative — `collect::<Result<Vec<_>, _>>()` — throws away 9 997.
//! * **Parallelism changes completion order, so the merge restores order.** Workers read files out of a shared queue,
//!   so finishers arrive in a nondeterministic order. Records carry `(file, line)` and are sorted at the end, which
//!   is why `the_report_is_identical_for_any_worker_count` can compare whole reports. A parallel scan whose output
//!   order depends on the schedule is untestable, and usually unreproducible in an incident too.
//! * **Sources are in memory, and time is not involved.** A real scanner walks a filesystem; this one takes
//!   `Vec<Source>` so the tests are deterministic and cannot fail because of a stray `target/` directory. The parse
//!   rule is real (`key=value`, integer value), so the error paths are the ones a real scanner hits.
//! * **The error carries a location, not just a message.** `ScanError { file, line, message }` is what makes a report
//!   usable; "invalid number" without a file and a line is a support ticket, not a diagnostic.
//! * **No channel, and results are indexed.** The queue is a `Mutex<VecDeque>` of indices and each worker writes into
//!   its own slot, so there are no `Send` bounds on the parser and no message passing: the same shape as item 032,
//!   and for the same reason (results must be *indexed*, not appended in completion order).

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};
use std::thread;

/// An in-memory file: the scanner's unit of work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub name: String,
    pub body: String,
}

impl Source {
    pub fn new(name: &str, body: &str) -> Self {
        Self {
            name: name.to_owned(),
            body: body.to_owned(),
        }
    }
}

/// One `key=value` line that parsed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Record {
    pub file: String,
    pub line: usize,
    pub key: String,
    pub value: u64,
}

/// One line that did not parse, with enough context to fix it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScanError {
    pub file: String,
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ScanReport {
    pub records: Vec<Record>,
    pub errors: Vec<ScanError>,
    pub files: usize,
    pub bytes: usize,
}

/// Parses one file. Errors are collected, not returned early: the remaining lines still matter.
fn scan_one(source: &Source, records: &mut Vec<Record>, errors: &mut Vec<ScanError>) {
    for (index, line) in source.body.lines().enumerate() {
        let line_number = index + 1;
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            errors.push(ScanError {
                file: source.name.clone(),
                line: line_number,
                message: String::from("expected key=value"),
            });
            continue;
        };
        match value.trim().parse::<u64>() {
            Ok(value) => records.push(Record {
                file: source.name.clone(),
                line: line_number,
                key: key.trim().to_owned(),
                value,
            }),
            Err(error) => errors.push(ScanError {
                file: source.name.clone(),
                line: line_number,
                message: format!("invalid number {:?}: {error}", value.trim()),
            }),
        }
    }
}

/// Scans every source on up to `workers` threads; the report is sorted and therefore deterministic.
pub fn scan(sources: Vec<Source>, workers: usize) -> ScanReport {
    let files = sources.len();
    let bytes = sources.iter().map(|source| source.body.len()).sum();
    if sources.is_empty() {
        return ScanReport::default();
    }
    // why: at least one worker (zero would do no work at all) and at most one per file (extra threads would find an
    // empty queue and exit).
    let workers = workers.clamp(1, files);

    let queue = Mutex::new((0..files).collect::<VecDeque<_>>());
    // One result slot per file: no ordering assumptions about who finishes first.
    let slots: Vec<Mutex<(Vec<Record>, Vec<ScanError>)>> = (0..files)
        .map(|_| Mutex::new((Vec::new(), Vec::new())))
        .collect();

    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    // The queue lock is dropped before parsing: holding it would serialise every worker.
                    let next = queue
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .pop_front();
                    let Some(index) = next else { break };
                    let mut slot = slots[index].lock().unwrap_or_else(PoisonError::into_inner);
                    let (records, errors) = &mut *slot;
                    scan_one(&sources[index], records, errors);
                }
            });
        }
    });

    let mut report = ScanReport {
        records: Vec::new(),
        errors: Vec::new(),
        files,
        bytes,
    };
    for slot in slots {
        let (mut records, mut errors) = slot.into_inner().unwrap_or_else(PoisonError::into_inner);
        report.records.append(&mut records);
        report.errors.append(&mut errors);
    }
    // The merge is where determinism is restored: workers finished in any order, the report does not.
    report.records.sort();
    report.errors.sort();
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Vec<Source> {
        vec![
            Source::new("a.conf", "alpha=1\nbeta=2\n"),
            Source::new("b.conf", "# a comment\n\nbeta=3\ngamma=4\n"),
            Source::new("c.conf", "delta = 5 \n"),
        ]
    }

    #[test]
    fn records_carry_file_and_line() {
        let report = scan(tree(), 4);
        assert_eq!(report.files, 3);
        assert_eq!(report.records.len(), 5);
        assert_eq!(
            report.records[0],
            Record {
                file: String::from("a.conf"),
                line: 1,
                key: String::from("alpha"),
                value: 1
            }
        );
        assert_eq!(
            report.records[4].key, "delta",
            "spaces around the separator are trimmed"
        );
        assert_eq!(report.errors, vec![]);
    }

    #[test]
    fn the_report_is_identical_for_any_worker_count() {
        let serial = scan(tree(), 1);
        for workers in [2, 3, 8, 64] {
            assert_eq!(scan(tree(), workers), serial, "workers changed the report");
        }
    }

    #[test]
    fn a_bad_line_becomes_an_error_and_the_rest_still_scans() {
        let sources = vec![
            Source::new("good.conf", "ok=1\n"),
            Source::new(
                "bad.conf",
                "first=1\nnonsense\nthird=not-a-number\nlast=4\n",
            ),
        ];
        let report = scan(sources, 2);
        assert_eq!(report.records.len(), 3, "first, last, and the good file");
        assert_eq!(report.errors.len(), 2);
        assert_eq!(
            (report.errors[0].file.as_str(), report.errors[0].line),
            ("bad.conf", 2)
        );
        assert!(report.errors[0].message.contains("expected key=value"));
        assert_eq!(
            (report.errors[1].file.as_str(), report.errors[1].line),
            ("bad.conf", 3)
        );
        assert!(report.errors[1].message.contains("invalid number"));
    }

    #[test]
    fn errors_are_ordered_by_file_then_line() {
        let sources = vec![
            Source::new("z.conf", "bad\n"),
            Source::new("a.conf", "also bad\nand this\n"),
            Source::new("m.conf", "nope\n"),
        ];
        let report = scan(sources, 8);
        let located: Vec<(&str, usize)> = report
            .errors
            .iter()
            .map(|error| (error.file.as_str(), error.line))
            .collect();
        assert_eq!(
            located,
            [("a.conf", 1), ("a.conf", 2), ("m.conf", 1), ("z.conf", 1)]
        );
    }

    #[test]
    fn an_empty_tree_and_an_empty_file_are_both_fine() {
        assert_eq!(scan(Vec::new(), 4), ScanReport::default());
        let report = scan(vec![Source::new("empty.conf", "")], 4);
        assert_eq!(report.files, 1);
        assert_eq!(report.bytes, 0);
        assert!(report.records.is_empty() && report.errors.is_empty());
    }

    #[test]
    fn the_same_key_in_two_files_is_reported_twice() {
        let sources = vec![
            Source::new("one.conf", "limit=10\n"),
            Source::new("two.conf", "limit=20\n"),
        ];
        let report = scan(sources, 2);
        assert_eq!(
            report.records.len(),
            2,
            "a scanner reports, it does not resolve conflicts"
        );
        assert_eq!(report.records[0].value, 10);
        assert_eq!(report.records[1].value, 20);
    }

    #[test]
    fn zero_workers_runs_serially() {
        let report = scan(tree(), 0);
        assert_eq!(report.records.len(), 5);
        assert_eq!(report.files, 3);
    }

    #[test]
    fn every_file_is_visited_exactly_once() {
        // A thousand sources with one record each: a duplicated index would show up as a duplicate key.
        let sources: Vec<Source> = (0..1_000)
            .map(|index| {
                Source::new(
                    &format!("f{index:04}.conf"),
                    &format!("k{index}= {index}\n"),
                )
            })
            .collect();
        let report = scan(sources, 8);
        assert_eq!(report.files, 1_000);
        assert_eq!(report.records.len(), 1_000);
        let mut keys: Vec<&str> = report
            .records
            .iter()
            .map(|record| record.key.as_str())
            .collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), 1_000, "no file was scanned twice");
    }
}
