<!-- extended item: over the 60-minute main-ladder budget -->
# 002 — Mini async executor

## Problem

- `block_on(future) -> F::Output` — the primitive: poll, `park` on `Pending`, `unpark` from the waker. - `Executor::spawn(future)` — hands a `Future<Output = ()> + Send + 'static` to the ready queue. - `Executor::run_until_idle() -> usize` — polls every ready task until none are ready; returns the poll count. - `Executor::pending()` / `scheduled()` — queue depth and total schedules, so a forgetful future is observable. - `YieldOnce` — a future that is `Pending` exactly once and wakes itself.

## Examples

`cargo test` runs the assertions.

## Interface

The public API and tests are in `src/lib.rs` (or `src/main.rs`).

## Run

```sh
cd "rust/practices/extended/002 --- mini_async_executor"
cargo test --offline
```
