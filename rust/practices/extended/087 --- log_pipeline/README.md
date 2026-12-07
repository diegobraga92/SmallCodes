<!-- extended item: over the 60-minute main-ladder budget -->
# 087 — Bounded log pipeline

A small `log ingest` CLI that puts the whole toolbox in one program: a
hand-written ring buffer, a hand-written argument parser, a file reader and
writer, generics with associated types, traits and trait composition, async at
the edges, atomics, condition variables, and a worker pool. Nothing is imported
that a standard library call could do, so every mechanism is visible.

## Problem

Write a command that reads a log file, parses each line into a record, filters
it by level, and writes two artefacts: a TSV file with every accepted record and
a summary report with counters plus the last few records.

The interesting constraint is that the pipeline is **bounded**. A 2 GiB file
must go through in a few megabytes of memory, so the readers and writers are
coupled by queues with fixed capacity, and any thread that outruns its consumer
blocks instead of buffering. That single decision is what turns "wire some
threads together" into a concurrency exercise:

```text
 reader thread ──submit()──▶ [job queue] ──pop()──▶ N worker threads
                                                        │
                                                   accept()
                                                        ▼
                                                 [record queue]
                                                        │ pop()
                                                        ▼
                                              aggregator thread ──▶ FileSink
                                                                └──▶ CountingSink
                                                                └──▶ TailSink
```

Build these pieces, each in its own module:

1. `RingBuffer<T>` — fixed capacity, O(1) push and pop, overwrite-the-oldest
   when full, iteration oldest to newest, and a `Drop` that runs exactly once
   per live value. No `unsafe`.
2. `BoundedQueue<T>` — a mutex, two condition variables (`not_full`,
   `not_empty`) and a closed flag, all under one lock. `push` blocks while full.
   `pop` blocks while empty. `close` wakes everybody, refuses new items, but
   still lets a consumer drain what is already inside.
3. `Level`, `RawRecord<'a>`, `Record` and `ParseError` — an `INFO target:
   message` grammar that borrows on the way in and owns on the way out, with a
   `Display` error enum written by hand.
4. `Stats` — `AtomicU64` counters with `Relaxed` ordering, plus an abort flag
   stored `Release` and loaded `Acquire`, because it publishes the work counted
   before it.
5. `Sink` — a one-method trait with an associated item type, plus `TailSink`
   (a ring buffer), `FileSink` (a `BufWriter`), `CountingSink`, and the
   combinators `Filtered`, `Fanout`, `Flatten` and `QueueSink`.
6. `WorkerPool<H: Handler, S: Sink>` — N threads, one shared sink behind a
   mutex, a panicking handler counted and survived with `catch_unwind`, a
   failing sink treated as fatal and surfaced once from `shutdown`.
7. `cli` — flags, `--flag=value`, short flags, `--`, defaults, environment
   variables, and validation, with the environment passed in as a parameter so
   every precedence rule is testable.
8. `run(args) -> Result<Summary, PipelineError>` — the async wrapper that keeps
   blocking work off the reactor, caps the run with a timeout, and writes the
   report atomically.

The result must hold three properties, and the tests must prove them rather than
assume them:

- **Nothing is lost.** `lines_read == lines_parsed + lines_dropped`, and the
  number of lines in the records file equals `records_written`.
- **Nothing hangs.** Every blocking wait has a matching `close` on the path that
  could otherwise leave a producer parked forever.
- **Nothing is half-written.** The report is written to a temporary file and
  renamed into place, so a crash leaves the previous report intact.

Deliberate constraints:

- `tokio` is the only dependency, with `rt-multi-thread`, `macros`, `sync` and
  `time`. No `clap` (you are writing the parser), no `tempfile` (use
  `std::env::temp_dir()` with the pid and a timestamp), no `rayon`, no `crossbeam`.
- No `unsafe`.
- No `sleep` to order threads in a test: use a `Barrier`, a channel with
  `recv_timeout`, or a condition you can observe. A test that passes because a
  machine was slow is not a test.
- The tail is *arrival* order, not file order. With `--workers 1` the two are
  the same, which is why only the single-worker test asserts an order.

## Examples

Given `app.log`:

```text
info app: started
warn db: slow
error app: boom
not a log line
debug net: ping
```

run it with a two-record tail and the debug level admitted:

```sh
cargo run --offline -- --input app.log --output records.tsv --window 2 --workers 2 --min-level debug
```

```text
log_pipeline: read 5, parsed 4, dropped 1, written 4, panics 0
records: /tmp/demo/records.tsv
report:  /tmp/demo/records.tsv.summary.tsv
```

`records.tsv` — one accepted record per line, `LEVEL<TAB>target<TAB>message`:

```text
INFO	app	started
ERROR	app	boom
WARN	db	slow
DEBUG	net	ping
```

The order above is *completion* order: two workers raced. Everything else about
the file is deterministic.

`records.tsv.summary.tsv` — derived from the output name, written last, in one
rename:

```text
# log_pipeline report
lines_read	5
lines_parsed	4
lines_dropped	1
records_written	4
handler_panics	0
aborted	false
records_file	/tmp/demo/records.tsv
tail_length	2
--- tail (oldest first) ---
WARN	db	slow
DEBUG	net	ping
```

Poke at the failure paths; each one has an exit code rather than a stack trace:

```sh
log_pipeline --input app.log --output out.tsv --verbose
# log_pipeline: unknown flag "--verbose", try --help   ... exit 2

log_pipeline
# log_pipeline: missing required --input, try --help   ... exit 2

log_pipeline --input nope.log --output out.tsv
# log_pipeline: input nope.log: No such file or directory (os error 2)   ... exit 1
```

Shrink the queues until the producers have to wait, and the counters do not
move at all — that is the point of backpressure:

```sh
cargo run --offline -- --input big.log --output records.tsv --queue 1 --workers 4
```

Stop reading halfway through a file. The byte cap can land mid-line; the
fragment is then parsed, rejected, and counted as dropped, never lost silently:

```sh
cargo run --offline -- --input app.log --output records.tsv --max-bytes 20
# lines_read 2, lines_parsed 1, lines_dropped 1
```

Skip the chatter:

```sh
cargo run --offline -- --input app.log --output records.tsv --min-level warn
# records.tsv holds only WARN and ERROR
```

## Interface

`cargo doc --offline --no-deps --open` has the full signatures; the map is:

| Module | What it owns |
|---|---|
| `ring` | `RingBuffer<T>`: storage for both queues and the tail window |
| `queue` | `BoundedQueue<T>`, `Closed`, `TryPushError<T>`: backpressure |
| `record` | `Level`, `RawRecord<'a>`, `Record`, `ParseError`, `parse_line` |
| `stats` | `Stats`, `Snapshot`: shared counters and the abort flag |
| `sink` | `Sink`, `TailSink`, `FileSink`, `CountingSink`, `Filtered`, `Fanout`, `Flatten`, `QueueSink`, `pump` |
| `pool` | `Handler`, `WorkerPool`, `PoolError`, `SubmitError` |
| `cli` | `Args`, `Command`, `CliError`, `USAGE`, `parse` |
| `report` | `Summary`, `write_report`, `write_atomically` |
| root | `run`, `with_timeout`, `PipelineError` and re-exports of all of the above |

The two traits are the whole abstraction budget:

```rust
pub trait Sink {
    type Item;
    fn accept(&mut self, item: Self::Item) -> io::Result<()>;
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}

pub trait Handler: Send + Sync + 'static {
    type Input: Send + 'static;
    type Output: Send + 'static;
    fn handle(&self, input: Self::Input) -> Self::Output;   // &self, so workers share it
}
```

A pool is generic over both, which is why the pipeline is one concrete type:

```rust
WorkerPool<ParseHandler, Flatten<QueueSink<Record>>>
```

and why the aggregator can fan the same record stream into a file, a counter and
a ring buffer without any of those knowing about the others.

Flags, one row per option:

| Flag | Default | Meaning |
|---|---|---|
| `-i, --input <FILE>` | required | log file to read |
| `-o, --output <FILE>` | required | TSV file for accepted records |
| `-r, --report <FILE>` | `<output>.summary.tsv` | summary report |
| `-w, --window <N>` | `16` | records kept for the tail section |
| `-j, --workers <N>` | `4` | parser threads |
| `-q, --queue <N>` | `64` | capacity of each bounded queue |
| `-l, --min-level <LEVEL>` | `info` | drop records below this level |
| `-m, --max-bytes <N>` | none | stop reading after N bytes |
| `-t, --timeout-ms <N>` | `60000` | give up on the run after N ms |
| `-h, --help` | | print usage, exit 0 |
| `-V, --version` | | print version, exit 0 |

Each option also reads an environment variable — `LOG_PIPELINE_INPUT`,
`LOG_PIPELINE_OUTPUT`, `LOG_PIPELINE_REPORT`, `LOG_PIPELINE_WINDOW`,
`LOG_PIPELINE_WORKERS`, `LOG_PIPELINE_QUEUE`, `LOG_PIPELINE_MIN_LEVEL`,
`LOG_PIPELINE_MAX_BYTES`, `LOG_PIPELINE_TIMEOUT_MS`. Precedence is flag,
environment, default, in that order, and there is a test for each step.

Exit codes: `0` finished (including `--help`), `1` the run failed, `2` the
command line was rejected.

## Run

```sh
cd "rust/practices/extended/087 --- log_pipeline"
cargo test --offline
cargo clippy --offline --all-targets -- -D warnings
cargo fmt --check
cargo run --offline -- --input app.log --output records.tsv --report report.tsv
```

Sixty-nine tests, and they are split so a failure points at one idea:

| Where | Count | What it pins down |
|---|---|---|
| `src/ring.rs` | 8 | FIFO order, wrap-around, overwrite semantics, drop-exactly-once |
| `src/record.rs` | 8 | grammar, case-insensitive levels, every `ParseError` variant |
| `src/stats.rs` | 3 | atomic counters sum, abort flag publishes earlier work |
| `src/queue.rs` | 8 | blocking push and pop, `close` wakes both sides, drain-after-close |
| `src/sink.rs` | 8 | windowing, TSV output, filtering, fanout, `None` swallowing |
| `src/pool.rs` | 6 | every input appears once, panic isolation, fatal sink error |
| `src/cli.rs` | 14 | flag forms, precedence, every rejection message |
| `src/report.rs` | 4 | counter layout, atomic replace, no temp files left behind |
| `src/lib.rs` | 4 | handler counters, abort, byte cap, timeout helper |
| `tests/pipeline.rs` | 6 | whole runs: counters agree with files, 3000 lines through a 2-slot queue |

Two of those are worth running on their own, because they are the ones that
would hang if the shutdown paths were wrong:

```sh
cargo test --offline -- --exact queue::tests::close_wakes_a_blocked_pusher_with_closed
cargo test --offline -- --exact pool::tests::a_fatal_sink_error_releases_a_blocked_producer
```

Both finish in milliseconds when `close` reaches every waiter, and never
otherwise.

The deliverable rules this item follows — headings, a `src/` beside the
`Cargo.toml`, no `unsafe` without a note — are written down in
[the artefact contract](../../../../docs/ARTEFACT.md).
