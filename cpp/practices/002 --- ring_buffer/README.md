# 002 — Ring buffer with wraparound

**Level:** 2/5 (core) · **Time:** 45 min · **Topics:** `containers`, `algorithms`

## Problem

A fixed-capacity FIFO that never shifts elements: a read and a write index that both wrap, and a size that disambiguates full from empty.

## Interface

Declarations live in `ring_buffer.hpp` under `namespace ladder`; `tests.cpp` is the
contract. The reference implementation, demo and build live in `solution/`.

## Exercise

Implement `ring_buffer.cpp` (and add your own checks if useful). Attempt the task
before opening `solution/`.

## Run

```sh
cd "cpp/practices/002 --- ring_buffer"
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
# reference:
cd solution && cmake -S . -B build && cmake --build build -j && ctest --test-dir build --output-on-failure
```
