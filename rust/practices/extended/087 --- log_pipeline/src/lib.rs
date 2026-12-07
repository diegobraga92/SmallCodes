//! A bounded log ingest pipeline, assembled from parts that each own one idea.
//!
//! The exercise is a `wc -l`-sized program on purpose: every piece has to earn
//! its place, and the interesting part is how they meet.
//!
//! ```text
//!  reader thread ──submit()──▶ [job queue] ──pop()──▶ worker pool ──accept()──▶ [record queue]
//!                                                                                     │
//!                                                        aggregator thread ◀──pop()────┘
//!                                                                 │
//!                                            Fanout ─▶ FileSink, CountingSink, TailSink
//! ```
//!
//! * [`ring::RingBuffer`] stores both queues and the tail window: fixed memory,
//!   no allocation while flipping.
//! * [`queue::BoundedQueue`] adds a mutex, two condition variables and a closed
//!   flag, which is what turns "unbounded channel" into "backpressure".
//! * [`pool::WorkerPool`] runs a [`pool::Handler`] on N threads and funnels the
//!   results into one [`sink::Sink`]. A panicking handler is counted; a failing
//!   sink stops the run with a single error.
//! * [`sink::Sink`] is a one-method trait with an associated item type, so
//!   [`sink::TailSink`], [`sink::FileSink`] and [`sink::CountingSink`] compose
//!   through [`sink::Fanout`] without any of them knowing about the others.
//! * [`stats::Stats`] shares `Relaxed` counters and one `Release`/`Acquire` abort
//!   flag between all of those threads.
//! * [`run`] is the async wrapper: it keeps blocking work off the reactor with
//!   `spawn_blocking`, caps the whole run with a timeout, and writes the report
//!   atomically.
//!
//! Three properties are tested rather than assumed:
//!
//! 1. **Nothing is lost.** `lines_read == lines_parsed + lines_dropped`, and
//!    every parsed record reaches the file.
//! 2. **Nothing hangs.** Every blocking wait has a matching `close` on the path
//!    that could otherwise leave a producer parked forever.
//! 3. **Nothing is half-written.** The report is renamed into place, so a crash
//!    leaves the old one intact.
//!
//! Run it with `cargo run --offline -- --input app.log --output records.tsv`.

pub mod cli;
pub mod pool;
pub mod queue;
pub mod record;
pub mod report;
pub mod ring;
pub mod sink;
pub mod stats;

pub use cli::{Args, CliError, Command};
pub use pool::{Handler, PoolError, SubmitError, WorkerPool};
pub use queue::{BoundedQueue, Closed, TryPushError};
pub use record::{Level, ParseError, RawRecord, Record, parse_line};
pub use report::{Summary, write_report};
pub use ring::RingBuffer;
pub use sink::{
    CountingSink, Fanout, FileSink, Filtered, Flatten, QueueSink, Sink, TailSink, pump,
};
pub use stats::{Snapshot, Stats};

use std::fmt;
use std::fs::File;
use std::future::Future;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// The exact pool the pipeline builds. Written once as an alias because the
/// nested generics are the point of the exercise, not a typo.
type PipelinePool = WorkerPool<ParseHandler, Flatten<QueueSink<Record>>>;

/// Why a whole run failed.
///
/// Errors carry the stage and the path, because "No such file or directory" on
/// its own does not tell anyone which of the three files was the problem.
#[derive(Debug)]
pub enum PipelineError {
    Io {
        stage: &'static str,
        path: PathBuf,
        source: io::Error,
    },
    Pool(PoolError),
    Panic(&'static str),
    Join(String),
    Timeout {
        millis: u64,
    },
}

impl fmt::Display for PipelineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PipelineError::Io {
                stage,
                path,
                source,
            } => write!(formatter, "{stage} {}: {source}", path.display()),
            PipelineError::Pool(error) => write!(formatter, "worker pool: {error}"),
            PipelineError::Panic(thread) => write!(formatter, "the {thread} thread panicked"),
            PipelineError::Join(message) => {
                write!(
                    formatter,
                    "the pipeline task could not be joined: {message}"
                )
            }
            PipelineError::Timeout { millis } => {
                write!(formatter, "the pipeline did not finish within {millis} ms")
            }
        }
    }
}

impl std::error::Error for PipelineError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            PipelineError::Io { source, .. } => Some(source),
            PipelineError::Pool(error) => Some(error),
            PipelineError::Panic(_) | PipelineError::Join(_) | PipelineError::Timeout { .. } => {
                None
            }
        }
    }
}

impl From<PoolError> for PipelineError {
    fn from(error: PoolError) -> Self {
        PipelineError::Pool(error)
    }
}

fn io_error(stage: &'static str, path: &Path, source: io::Error) -> PipelineError {
    PipelineError::Io {
        stage,
        path: path.to_path_buf(),
        source,
    }
}

/// Awaits `future` for at most `millis` milliseconds.
///
/// The limit is a backstop, not a scheduler: when it fires, the caller is
/// released and no report is written, but the blocking pipeline thread keeps
/// finishing its current work in the background. Cancelling a thread is not
/// something Rust does, so pretending otherwise would be a lie.
pub async fn with_timeout<F, T>(millis: u64, future: F) -> Result<T, PipelineError>
where
    F: Future<Output = T>,
{
    match tokio::time::timeout(Duration::from_millis(millis), future).await {
        Ok(value) => Ok(value),
        Err(_) => Err(PipelineError::Timeout { millis }),
    }
}

/// Runs one ingest from start to finish, including the report.
///
/// The pipeline itself is entirely synchronous — three kinds of thread and two
/// queues — and it runs inside `spawn_blocking`. That is the whole async story
/// here, and it is the honest one: no reactor thread ever blocks on a mutex, a
/// `read`, or a `write`, and none of that work needed to be async to begin with.
pub async fn run(args: Args) -> Result<Summary, PipelineError> {
    let millis = args.timeout_ms;
    let joined = with_timeout(millis, tokio::task::spawn_blocking(move || pipeline(args))).await?;
    let summary = joined.map_err(|join_error| PipelineError::Join(join_error.to_string()))??;

    let report_path = summary.report_path.clone();
    let text = summary.to_tsv();
    write_report(report_path.clone(), text)
        .await
        .map_err(|source| io_error("report", &report_path, source))?;
    Ok(summary)
}

/// The synchronous pipeline: open both files, then run reader, workers and
/// aggregator against two bounded queues.
fn pipeline(args: Args) -> Result<Summary, PipelineError> {
    // Both files are opened before any thread starts, so a bad path fails here
    // instead of stranding a half-built pipeline.
    let input = File::open(&args.input).map_err(|source| io_error("input", &args.input, source))?;
    let output =
        File::create(&args.output).map_err(|source| io_error("output", &args.output, source))?;

    let stats = Arc::new(Stats::new());
    let records = Arc::new(BoundedQueue::new(args.queue_capacity));

    let aggregate_queue = Arc::clone(&records);
    let aggregate_stats = Arc::clone(&stats);
    let window = args.window;
    let aggregator = thread::Builder::new()
        .name(String::from("aggregator"))
        .spawn(move || {
            let tail = aggregate(&aggregate_queue, window, output, &aggregate_stats);
            // Whether it succeeded or failed, producers must not stay blocked.
            aggregate_queue.close();
            tail
        })
        .map_err(|error| PipelineError::Join(error.to_string()))?;

    let mut pool = WorkerPool::new(
        args.workers,
        args.queue_capacity,
        ParseHandler {
            stats: Arc::clone(&stats),
            min_level: args.min_level,
        },
        Flatten::new(QueueSink::new(Arc::clone(&records))),
        Arc::clone(&stats),
    )
    .map_err(PipelineError::Pool)?;

    // The current thread is the reader: it is the one that must slow down when
    // the queues fill, and blocking it is how backpressure reaches the file.
    let read_result = read_and_submit(input, args.max_bytes, &stats, &pool);
    let pool_result = pool.shutdown();
    records.close();
    let tail_result = aggregator
        .join()
        .map_err(|_| PipelineError::Panic("aggregator"))?;

    // Reported in causal order: the reader's failure explains the rest.
    read_result.map_err(|source| io_error("input", &args.input, source))?;
    let tail = tail_result.map_err(|source| io_error("output", &args.output, source))?;
    pool_result.map_err(|source| io_error("output", &args.output, source))?;

    Ok(Summary {
        stats: stats.snapshot(),
        tail,
        records_path: args.output,
        report_path: args.report,
    })
}

/// Drains the record queue into the file and the tail window until it closes.
///
/// `Fanout` is what makes "write it and remember the last few" a single sink
/// instead of two branches inside the loop.
fn aggregate(
    queue: &BoundedQueue<Record>,
    window: usize,
    file: File,
    stats: &Arc<Stats>,
) -> io::Result<Vec<Record>> {
    let mut fanout = Fanout::new(
        TailSink::new(window),
        Fanout::new(FileSink::new(file), CountingSink::new(Arc::clone(stats))),
    );
    while let Some(record) = queue.pop() {
        fanout.accept(record)?;
    }
    fanout.flush()?;
    let (tail, _rest) = fanout.into_parts();
    Ok(tail.into_records())
}

/// Turns one raw line into zero or one record, and counts the outcome.
struct ParseHandler {
    stats: Arc<Stats>,
    min_level: Level,
}

impl Handler for ParseHandler {
    type Input = String;
    type Output = Option<Record>;

    fn handle(&self, line: String) -> Self::Output {
        match parse_line(&line) {
            Ok(raw) if raw.level >= self.min_level => {
                self.stats.line_parsed();
                Some(Record::from(raw))
            }
            // Below the threshold, or not a log line at all: both count as
            // dropped, because from the report's point of view they are the
            // same loss and the counters must still add up.
            Ok(_) | Err(_) => {
                self.stats.line_dropped();
                None
            }
        }
    }
}

/// Reads the file line by line and blocks on `submit` whenever the pool is full.
///
/// `submit` blocking is the backpressure: with a fast disk and slow parsers, the
/// reader is exactly as fast as the workers, and memory stays bounded by the two
/// queue capacities.
fn read_and_submit(
    file: File,
    max_bytes: Option<u64>,
    stats: &Stats,
    pool: &PipelinePool,
) -> io::Result<()> {
    let mut reader: Box<dyn BufRead> = match max_bytes {
        // `take` stops the reader at the byte cap, mid-line if that is where the
        // cap lands; the leftover fragment is then parsed and dropped, not
        // silently lost.
        Some(limit) => Box::new(BufReader::new(file).take(limit)),
        None => Box::new(BufReader::new(file)),
    };

    let mut buffer = Vec::new();
    loop {
        if stats.is_aborted() {
            break;
        }
        buffer.clear();
        if reader.read_until(b'\n', &mut buffer)? == 0 {
            break;
        }
        stats.line_read();
        while buffer.ends_with(b"\n") || buffer.ends_with(b"\r") {
            buffer.pop();
        }

        match std::str::from_utf8(&buffer) {
            Ok(line) => {
                // `Closed` means a worker hit a fatal sink error and closed the
                // queue; there is nowhere to put this line, so stop reading.
                if pool.submit(line.to_owned()).is_err() {
                    break;
                }
            }
            Err(_) => stats.line_dropped(),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "log_pipeline_lib_{tag}_{}_{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    /// A pool of the exact production type, with a record queue nobody drains.
    fn pool_for(stats: &Arc<Stats>, min_level: Level) -> PipelinePool {
        let records = Arc::new(BoundedQueue::new(8));
        WorkerPool::new(
            1,
            8,
            ParseHandler {
                stats: Arc::clone(stats),
                min_level,
            },
            Flatten::new(QueueSink::new(records)),
            Arc::clone(stats),
        )
        .expect("the pool starts")
    }

    #[test]
    fn the_handler_parses_filters_and_counts() {
        let stats = Arc::new(Stats::new());
        let handler = ParseHandler {
            stats: Arc::clone(&stats),
            min_level: Level::Warn,
        };

        let kept = handler
            .handle(String::from("warn app: disk"))
            .expect("kept");
        assert_eq!(kept.level, Level::Warn);
        assert_eq!(kept.message, "disk");
        assert!(handler.handle(String::from("info app: chatty")).is_none());
        assert!(handler.handle(String::from("not a log line")).is_none());

        let snapshot = stats.snapshot();
        assert_eq!(snapshot.lines_parsed, 1);
        assert_eq!(snapshot.lines_dropped, 2);
    }

    #[test]
    fn the_reader_stops_before_the_first_line_when_the_run_is_aborted() {
        let dir = temp_dir("abort");
        let path = dir.join("input.log");
        std::fs::write(&path, "info app: one\ninfo app: two\n").expect("write");
        let file = File::open(&path).expect("open");

        let stats = Arc::new(Stats::new());
        stats.request_abort();
        let mut pool = pool_for(&stats, Level::Trace);

        read_and_submit(file, None, &stats, &pool).expect("stopping early is not an error");
        assert_eq!(stats.snapshot().lines_read, 0, "the flag was already set");
        assert_eq!(pool.queued(), 0);
        pool.shutdown().expect("clean shutdown");
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn a_byte_cap_truncates_the_last_line_and_the_counters_still_add_up() {
        let dir = temp_dir("cap");
        let path = dir.join("input.log");
        std::fs::write(&path, "INFO app: one\nINFO app: two\n").expect("write");
        let file = File::open(&path).expect("open");

        let stats = Arc::new(Stats::new());
        let mut pool = pool_for(&stats, Level::Trace);

        // The cap lands six bytes into the second line: one whole line, one
        // fragment, and nothing lost without being counted.
        read_and_submit(file, Some(20), &stats, &pool).expect("reads what it can");
        pool.shutdown().expect("clean shutdown");

        let snapshot = stats.snapshot();
        assert_eq!(snapshot.lines_read, 2);
        assert_eq!(snapshot.lines_parsed, 1, "the whole line");
        assert_eq!(snapshot.lines_dropped, 1, "the fragment");
        assert_eq!(
            snapshot.lines_read,
            snapshot.lines_parsed + snapshot.lines_dropped,
            "every line read is accounted for"
        );
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[tokio::test]
    async fn with_timeout_returns_the_value_or_names_the_limit() {
        assert_eq!(with_timeout(5_000, async { 7 }).await.expect("in time"), 7);

        let error = with_timeout(1, std::future::pending::<()>())
            .await
            .expect_err("a pending future never finishes");
        assert!(
            matches!(error, PipelineError::Timeout { millis: 1 }),
            "expected a timeout, got {error}"
        );
        assert!(error.to_string().contains("1 ms"), "{error}");
    }
}
