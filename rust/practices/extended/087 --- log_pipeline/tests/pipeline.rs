//! End-to-end tests: they drive exactly what `main` drives, one full run at a
//! time.
//!
//! Two rules keep them honest and boring:
//!
//! * every assertion is on a *count* or on the *set* of records, because the
//!   worker pool makes arrival order non-deterministic by design. The one test
//!   that asserts order uses a single worker, where order is guaranteed,
//! * files live in a unique directory under `std::env::temp_dir()`, removed at
//!   the end, so runs cannot see each other's leftovers.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use log_pipeline::{Args, Level, PipelineError, run};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "log_pipeline_e2e_{tag}_{}_{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn args(dir: &Path, workers: usize, window: usize, queue_capacity: usize) -> Args {
    Args {
        input: dir.join("input.log"),
        output: dir.join("records.tsv"),
        report: dir.join("report.tsv"),
        window,
        workers,
        queue_capacity,
        min_level: Level::Trace,
        max_bytes: None,
        timeout_ms: 30_000,
    }
}

fn write_input(dir: &Path, body: &str) {
    std::fs::write(dir.join("input.log"), body).expect("write input");
}

#[tokio::test]
async fn a_run_writes_records_and_a_report_that_agree() {
    let dir = temp_dir("happy");
    write_input(
        &dir,
        "info app: started\nwarn db: slow\nbogus line\nerror app: boom\ninfo app: done\n",
    );

    // One worker, so the tail is the last two lines of the file.
    let summary = run(args(&dir, 1, 2, 4)).await.expect("the run succeeds");

    assert_eq!(summary.stats.lines_read, 5);
    assert_eq!(summary.stats.lines_parsed, 4);
    assert_eq!(summary.stats.lines_dropped, 1);
    assert_eq!(summary.stats.records_written, 4);
    assert_eq!(summary.stats.handler_panics, 0);
    assert!(!summary.stats.aborted);
    assert_eq!(summary.tail.len(), 2);
    assert_eq!(summary.tail[0].message, "boom");
    assert_eq!(summary.tail[1].message, "done");

    let records = std::fs::read_to_string(dir.join("records.tsv")).expect("records file");
    assert_eq!(
        records,
        "INFO\tapp\tstarted\nWARN\tdb\tslow\nERROR\tapp\tboom\nINFO\tapp\tdone\n"
    );

    let report = std::fs::read_to_string(dir.join("report.tsv")).expect("report file");
    assert!(report.starts_with("# log_pipeline report"), "{report}");
    assert!(report.contains("lines_read\t5"), "{report}");
    assert!(report.contains("records_written\t4"), "{report}");
    assert!(report.contains("tail_length\t2"), "{report}");
    assert!(report.contains("ERROR\tapp\tboom"), "{report}");

    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[tokio::test]
async fn every_line_is_accounted_for_with_a_tiny_queue_and_many_workers() {
    let dir = temp_dir("stress");
    let mut body = String::new();
    for index in 0..3000 {
        body.push_str(&format!("info app: line {index}\n"));
    }
    body.push_str("garbage\n");
    write_input(&dir, &body);

    // Four workers into a two-slot queue, and back into a two-slot queue: the
    // producers spend most of the run blocked, which is the point.
    let summary = run(args(&dir, 4, 8, 2)).await.expect("the run succeeds");

    assert_eq!(summary.stats.lines_read, 3001);
    assert_eq!(summary.stats.lines_parsed, 3000);
    assert_eq!(summary.stats.lines_dropped, 1);
    assert_eq!(summary.stats.records_written, 3000);
    assert_eq!(summary.tail.len(), 8);
    assert!(!summary.stats.aborted, "backpressure is not an abort");

    let records = std::fs::read_to_string(dir.join("records.tsv")).expect("records file");
    assert_eq!(records.lines().count(), 3000, "nothing lost or doubled");

    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[tokio::test]
async fn a_missing_input_names_the_path_and_creates_nothing() {
    let dir = temp_dir("missing");

    let error = run(args(&dir, 1, 4, 4)).await.expect_err("no input file");
    let message = error.to_string();
    assert!(message.contains("input.log"), "{message}");
    assert!(
        matches!(error, PipelineError::Io { stage: "input", .. }),
        "expected an input failure, got {error}"
    );
    assert!(!dir.join("records.tsv").exists(), "no half-built output");
    assert!(!dir.join("report.tsv").exists());

    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[tokio::test]
async fn an_unwritable_report_path_fails_after_the_records_are_safe() {
    let dir = temp_dir("report");
    write_input(&dir, "info app: one\n");

    let mut settings = args(&dir, 1, 4, 4);
    settings.report = dir.join("nested").join("report.tsv");
    let error = run(settings).await.expect_err("no such directory");

    assert!(
        matches!(
            error,
            PipelineError::Io {
                stage: "report",
                ..
            }
        ),
        "expected a report failure, got {error}"
    );
    assert!(error.to_string().contains("nested"), "{error}");
    assert!(
        dir.join("records.tsv").exists(),
        "the ingest itself had already finished"
    );
    assert!(!dir.join("report.tsv").exists());

    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[tokio::test]
async fn a_byte_cap_still_produces_a_complete_report() {
    let dir = temp_dir("cap");
    write_input(&dir, "info app: one\ninfo app: two\ninfo app: three\n");

    let mut settings = args(&dir, 1, 4, 4);
    // Twenty bytes holds the first line (14) and six bytes of the second.
    settings.max_bytes = Some(20);
    let summary = run(settings).await.expect("the run succeeds");

    assert_eq!(summary.stats.lines_read, 2);
    assert_eq!(summary.stats.lines_parsed, 1);
    assert_eq!(summary.stats.lines_dropped, 1);
    assert!(dir.join("report.tsv").exists());

    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[tokio::test]
async fn the_level_filter_drops_records_but_still_counts_every_line() {
    let dir = temp_dir("filter");
    write_input(&dir, "info app: chatty\nwarn app: hmm\nerror app: boom\n");

    let mut settings = args(&dir, 1, 4, 4);
    settings.min_level = Level::Warn;
    let summary = run(settings).await.expect("the run succeeds");

    assert_eq!(summary.stats.lines_read, 3);
    assert_eq!(summary.stats.lines_parsed, 2);
    assert_eq!(summary.stats.lines_dropped, 1);

    let records = std::fs::read_to_string(dir.join("records.tsv")).expect("records file");
    assert_eq!(records, "WARN\tapp\thmm\nERROR\tapp\tboom\n");

    std::fs::remove_dir_all(&dir).expect("cleanup");
}
