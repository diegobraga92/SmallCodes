# C++ projects

Multi-file / longer exercises that do not fit a single interview sitting. They
are kept as complete reference artefacts, outside the numbered practice ladder.

| Project | Focus |
|---------|-------|
| [lockfree-spsc-queue](lockfree-spsc-queue) | Lock-free single-producer/single-consumer queue with `std::atomic`. |
| [coroutine-mini-task](coroutine-mini-task) | C++20 coroutine `Task<T>` with `co_await`, `co_return` and exception propagation. |

## Run

```sh
cd "cpp/projects/<name>"
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/<name>
```
