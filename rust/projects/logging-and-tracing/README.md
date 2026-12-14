# logging-and-tracing

A small observability toolkit: a levelled logger behind a `Mutex` that is safe
to share across threads, plus RAII spans that record entry and exit around a
block even on early return.

## Run

```sh
cd rust/projects/logging-and-tracing
cargo test --offline
```
