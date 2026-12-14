# async-service

A compact Tokio service toolkit demonstrating four async patterns:

- bounded concurrency with `Semaphore` (`run_jobs`),
- graceful shutdown with `watch` + `tokio::select!` (`drain_until_shutdown`),
- cooperative cancellation with `tokio::time::timeout` (`with_timeout`),
- an async trait method using native `impl Future` (`AsyncCompute`).

## Run

```sh
cd rust/projects/async-service
cargo test --offline
```

See `tests/async_service.rs` for the behaviours.
