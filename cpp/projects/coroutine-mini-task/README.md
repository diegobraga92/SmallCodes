# Coroutine mini-task

A C++20 coroutine return type `Task<T>`:

- `promise_type` provides `get_return_object`, `initial_suspend`
  (`suspend_always` for laziness), `final_suspend`, `return_value` and
  `unhandled_exception`.
- `co_return value` stores into the promise; `co_await child` drives the child
  to completion and rethrows child exceptions at the parent's `co_await`.
- `run(task)` drives a lazy task to completion on the caller's thread.

## Run

```sh
cd cpp/projects/coroutine-mini-task
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/coroutine_mini_task --selftest
```
