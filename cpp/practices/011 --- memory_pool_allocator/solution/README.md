# Reference solution

Complete self-checking drill for the [exercise prompt](../README.md).

```sh
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/memory_pool_allocator
```
