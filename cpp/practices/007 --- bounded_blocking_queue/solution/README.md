# Reference solution

Reference implementation, demo and tests for the [exercise prompt](../README.md).

```sh
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/bounded_blocking_queue_demo
```
