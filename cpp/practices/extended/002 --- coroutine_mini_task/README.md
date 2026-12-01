<!-- extended item: over the 60-minute main-ladder budget -->
# 002 — Coroutine mini-task

## Problem

- `Task<T>` is a coroutine return type: `promise_type` provides `get_return_object`, `initial_suspend` (`suspend_always`, so the body is lazy), `final_suspend` (`suspend_always`, so the promise outlives the body), `return_value`, and `unhandled_exception`. - `co_return value` stores into the promise; `co_await other_task` runs the child to completion and yields its value; an exception in the child is rethrown at the parent's `co_await`. - `run(task)` drives a lazy task to completion on the calli

## Examples

Run the executable with no arguments for a demo, or `--selftest` for the tests.

## Interface

`main.cpp` is the complete translation unit; `--selftest` runs the assertions.

## Run

```sh
cd cpp/practices/extended
cmake -S . -B build
cmake --build build
ctest --test-dir build --output-on-failure
```
