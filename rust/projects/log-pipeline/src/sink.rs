//! Where records go.
//!
//! [`Sink`] is a one-method trait with an associated item type, which is what
//! lets the same worker pool feed a file, a counter or a ring buffer without
//! knowing what it is feeding. The wrappers show the three usual composition
//! moves:
//!
//! * [`Filtered`] adds a predicate,
//! * [`Fanout`] duplicates the stream,
//! * [`Flatten`] absorbs an `Option` before it reaches the inner sink,
//! * [`QueueSink`] turns a [`BoundedQueue`] into a sink, which is how the worker
//!   pool hands records to the aggregator thread.
//!
//! Every `accept` returns `io::Result<()>`: a sink is where real I/O can fail,
//! and the pool treats the first failure as fatal for the run.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::Arc;

use crate::queue::{BoundedQueue, Closed};
use crate::record::Record;
use crate::ring::RingBuffer;
use crate::stats::Stats;

/// A destination for items of type `Item`.
pub trait Sink {
    type Item;

    /// Consumes one item. An error here is fatal for the pipeline.
    fn accept(&mut self, item: Self::Item) -> io::Result<()>;

    /// Flushes buffered data. Free for sinks that do not buffer.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Pushes every item into `sink`, returning how many were accepted.
///
/// Generic over the source as well as the sink, so a `Vec<Record>`, a
/// `RingBuffer<Record>` or an iterator of clones all work.
pub fn pump<R, S>(items: R, sink: &mut S) -> io::Result<usize>
where
    R: IntoIterator<Item = S::Item>,
    S: Sink,
{
    let mut accepted = 0;
    for item in items {
        sink.accept(item)?;
        accepted += 1;
    }
    Ok(accepted)
}

/// Keeps the last `capacity` records in memory: the `tail -n` of the pipeline.
#[derive(Debug)]
pub struct TailSink {
    ring: RingBuffer<Record>,
}

impl TailSink {
    pub fn new(capacity: usize) -> Self {
        Self {
            ring: RingBuffer::new(capacity),
        }
    }

    /// Oldest first.
    pub fn snapshot(&self) -> Vec<Record> {
        self.ring.iter().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.ring.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ring.is_empty()
    }

    /// Consumes the sink and hands the window over without cloning.
    pub fn into_records(self) -> Vec<Record> {
        self.ring.into_iter().collect()
    }
}

impl Sink for TailSink {
    type Item = Record;

    fn accept(&mut self, item: Record) -> io::Result<()> {
        // The overwritten record is the whole point of a tail: it is discarded
        // on purpose, so the return value is dropped, not an error.
        let _ = self.ring.push(item);
        Ok(())
    }
}

/// Streams records as TSV into a buffered file handle.
///
/// Buffering matters: one `write` per record turns a 100k-line run into 100k
/// syscalls. `flush` is explicit because the pipeline wants the bytes on disk
/// *before* the report says how many were written.
#[derive(Debug)]
pub struct FileSink {
    out: BufWriter<File>,
}

impl FileSink {
    pub fn new(file: File) -> Self {
        Self {
            out: BufWriter::new(file),
        }
    }

    pub fn create(path: &Path) -> io::Result<Self> {
        Ok(Self::new(File::create(path)?))
    }
}

impl Sink for FileSink {
    type Item = Record;

    fn accept(&mut self, item: Record) -> io::Result<()> {
        self.out.write_all(item.to_tsv().as_bytes())?;
        self.out.write_all(b"\n")
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

/// Counts what reaches it, so the report can say how many records were stored.
#[derive(Debug)]
pub struct CountingSink {
    stats: Arc<Stats>,
}

impl CountingSink {
    pub fn new(stats: Arc<Stats>) -> Self {
        Self { stats }
    }
}

impl Sink for CountingSink {
    type Item = Record;

    fn accept(&mut self, _item: Record) -> io::Result<()> {
        self.stats.record_written();
        Ok(())
    }
}

/// Passes an item on only when the predicate says so.
///
/// The predicate sees `&Item`, so it cannot consume it: filtering must not be
/// allowed to steal data from the inner sink.
#[derive(Debug)]
pub struct Filtered<S, F> {
    inner: S,
    keep: F,
}

impl<S, F> Filtered<S, F> {
    pub fn new(inner: S, keep: F) -> Self {
        Self { inner, keep }
    }

    pub fn inner(&self) -> &S {
        &self.inner
    }
}

impl<S, F> Sink for Filtered<S, F>
where
    S: Sink,
    F: FnMut(&S::Item) -> bool,
{
    type Item = S::Item;

    fn accept(&mut self, item: Self::Item) -> io::Result<()> {
        if (self.keep)(&item) {
            self.inner.accept(item)
        } else {
            Ok(())
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Sends every item to both sinks.
#[derive(Debug)]
pub struct Fanout<A, B> {
    left: A,
    right: B,
}

impl<A, B> Fanout<A, B> {
    pub fn new(left: A, right: B) -> Self {
        Self { left, right }
    }

    /// Gives the two halves back, so a caller can harvest the tail after the
    /// run instead of reaching through the composition.
    pub fn into_parts(self) -> (A, B) {
        (self.left, self.right)
    }
}

impl<A, B> Sink for Fanout<A, B>
where
    A: Sink,
    A::Item: Clone,
    B: Sink<Item = A::Item>,
{
    type Item = A::Item;

    fn accept(&mut self, item: Self::Item) -> io::Result<()> {
        self.left.accept(item.clone())?;
        self.right.accept(item)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.left.flush()?;
        self.right.flush()
    }
}

/// Accepts `Option<Item>` and only forwards the `Some` halves.
///
/// This is how "the handler could not parse this line" stays out of the data
/// flow: the pool's output type is `Option<Record>`, the queue only ever sees
/// `Record`.
#[derive(Debug)]
pub struct Flatten<S> {
    inner: S,
}

impl<S> Flatten<S> {
    pub fn new(inner: S) -> Self {
        Self { inner }
    }

    pub fn inner(&self) -> &S {
        &self.inner
    }
}

impl<S> Sink for Flatten<S>
where
    S: Sink,
{
    type Item = Option<S::Item>;

    fn accept(&mut self, item: Self::Item) -> io::Result<()> {
        match item {
            Some(item) => self.inner.accept(item),
            None => Ok(()),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Turns a bounded queue into a sink.
///
/// `accept` blocks when the queue is full, which is exactly the backpressure the
/// pipeline wants: a slow aggregator slows the workers, not the file system.
#[derive(Debug)]
pub struct QueueSink<T> {
    queue: Arc<BoundedQueue<T>>,
}

impl<T> QueueSink<T> {
    pub fn new(queue: Arc<BoundedQueue<T>>) -> Self {
        Self { queue }
    }
}

impl<T: Send + 'static> Sink for QueueSink<T> {
    type Item = T;

    fn accept(&mut self, item: T) -> io::Result<()> {
        self.queue.push(item).map_err(|Closed| {
            io::Error::new(io::ErrorKind::BrokenPipe, "the record queue is closed")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Level;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn record(level: Level, target: &str, message: &str) -> Record {
        Record {
            level,
            target: target.to_owned(),
            message: message.to_owned(),
        }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "log_pipeline_sink_{tag}_{}_{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn tail_sink_keeps_only_the_window() {
        let mut sink = TailSink::new(2);
        for message in ["one", "two", "three"] {
            sink.accept(record(Level::Info, "app", message))
                .expect("in-memory");
        }
        assert_eq!(sink.len(), 2);
        let snapshot = sink.snapshot();
        assert_eq!(snapshot[0].message, "two");
        assert_eq!(snapshot[1].message, "three");
        let owned = sink.into_records();
        assert_eq!(owned.len(), 2, "into_records hands over the same window");
    }

    #[test]
    fn file_sink_writes_one_tsv_line_per_record_and_flushes() {
        let dir = temp_dir("file");
        let path = dir.join("records.tsv");
        let mut sink = FileSink::create(&path).expect("create");
        sink.accept(record(Level::Warn, "db", "slow query"))
            .expect("write");
        sink.accept(record(Level::Info, "app", "started"))
            .expect("write");
        sink.flush().expect("flush");

        let written = std::fs::read_to_string(&path).expect("read back");
        assert_eq!(written, "WARN\tdb\tslow query\nINFO\tapp\tstarted\n");
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn filtered_drops_what_the_predicate_rejects() {
        let mut sink = Filtered::new(TailSink::new(8), |record: &Record| {
            record.level >= Level::Warn
        });
        sink.accept(record(Level::Info, "app", "chatty"))
            .expect("skip");
        sink.accept(record(Level::Warn, "app", "hmm"))
            .expect("keep");
        sink.accept(record(Level::Error, "app", "boom"))
            .expect("keep");
        assert_eq!(sink.inner().len(), 2);
        let kept = sink.inner().snapshot();
        assert_eq!(kept[0].level, Level::Warn);
        assert_eq!(kept[1].level, Level::Error);
    }

    #[test]
    fn fanout_feeds_both_sinks() {
        let mut sink = Fanout::new(TailSink::new(4), TailSink::new(2));
        for message in ["a", "b", "c"] {
            sink.accept(record(Level::Info, "app", message))
                .expect("both accept");
        }
        let (left, right) = sink.into_parts();
        assert_eq!(left.len(), 3, "the wide sink kept everything");
        assert_eq!(right.len(), 2, "the narrow sink kept a tail");
        assert_eq!(right.snapshot()[1].message, "c");
    }

    #[test]
    fn flatten_swallows_none_and_forwards_some() {
        let mut sink = Flatten::new(TailSink::new(4));
        sink.accept(None).expect("a drop is not an error");
        sink.accept(Some(record(Level::Info, "app", "kept")))
            .expect("forwarded");
        assert_eq!(sink.inner().len(), 1);
    }

    #[test]
    fn a_queue_sink_blocks_the_line_between_two_structures() {
        let queue = Arc::new(BoundedQueue::new(2));
        let mut sink = QueueSink::new(Arc::clone(&queue));
        sink.accept(record(Level::Info, "app", "first"))
            .expect("room");
        assert_eq!(queue.len(), 1);
        queue.close();
        let error = sink
            .accept(record(Level::Info, "app", "second"))
            .expect_err("closed");
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
        assert_eq!(queue.len(), 1, "the refused record was not stored");
    }

    #[test]
    fn counting_sink_updates_the_shared_stats() {
        let stats = Arc::new(Stats::new());
        let mut sink = CountingSink::new(Arc::clone(&stats));
        for message in ["a", "b"] {
            sink.accept(record(Level::Info, "app", message))
                .expect("infallible");
        }
        assert_eq!(stats.snapshot().records_written, 2);
    }

    #[test]
    fn pump_returns_how_many_items_were_accepted() {
        let mut sink = TailSink::new(8);
        let records = vec![
            record(Level::Info, "app", "a"),
            record(Level::Info, "app", "b"),
            record(Level::Info, "app", "c"),
        ];
        assert_eq!(pump(records, &mut sink).expect("in-memory"), 3);
        assert_eq!(sink.len(), 3);

        let mut filtered = Filtered::new(TailSink::new(8), |record: &Record| record.message != "b");
        let records = vec![
            record(Level::Info, "app", "a"),
            record(Level::Info, "app", "b"),
        ];
        assert_eq!(
            pump(records, &mut filtered).expect("in-memory"),
            2,
            "pump counts what accept was called with, including skips"
        );
        assert_eq!(filtered.inner().len(), 1);
    }
}
