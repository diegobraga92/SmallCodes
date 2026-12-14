# Lock-free SPSC queue

A bounded single-producer/single-consumer queue using atomics and in-place
storage.

- `SpscQueue<T, Capacity>`: `Capacity` must be a non-zero power of two.
- `try_push` returns `false` when full, `try_pop` returns `false` when empty;
  neither blocks. `try_emplace` constructs a slot in place so move-only and
  non-default-constructible types work.
- FIFO order across wrap-around and across the thread boundary.
- A slot is constructed on write and destroyed on read; the destructor destroys
  exactly the live slots.

## Run

```sh
cd cpp/projects/lockfree-spsc-queue
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/lockfree_spsc_queue --selftest
```
