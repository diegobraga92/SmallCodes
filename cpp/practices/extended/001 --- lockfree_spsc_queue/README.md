<!-- extended item: over the 60-minute main-ladder budget -->
# 001 — Lock-free SPSC queue

## Problem

- `SpscQueue<T, Capacity>` holds exactly `Capacity` items (`Capacity` a power of two); `try_push` returns `false` when full and `try_pop` returns `false` when empty. Neither ever blocks. - `try_emplace(args...)` constructs the slot in place, so move-only and non-default-constructible types work and no temporary is created. - Ordering is FIFO, including across wrap-around and across the thread boundary. - A slot is constructed when it is written and destroyed when it is read; the destructor destr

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
