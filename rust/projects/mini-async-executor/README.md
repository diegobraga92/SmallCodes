# mini-async-executor

A from-scratch executor built on `std::task`:

- `block_on(future)` polls, parks on `Pending` and is woken by the waker.
- `Executor::spawn` enqueues `Future<Output = ()> + Send + 'static` tasks.
- `run_until_idle` polls ready tasks until the queue drains.
- `YieldOnce` demonstrates cooperative yielding via `Pending` + wake.

## Run

```sh
cd rust/projects/mini-async-executor
cargo test --offline
```
