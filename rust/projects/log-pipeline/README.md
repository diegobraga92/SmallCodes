# log-pipeline

A bounded log-ingest CLI that combines a hand-written ring buffer, argument
parser, file reader/writer, generics, traits, atomics, condition variables and a
worker pool.

It reads a log file, parses records, filters by level and writes a TSV of
accepted records plus a summary report with counters and the most recent rows.

## Run

```sh
cd rust/projects/log-pipeline
cargo test --offline
cargo run --offline -- --help
```
