# lockfree-spsc-queue

A bounded, lock-free single-producer/single-consumer queue built with
`AtomicUsize` indices and `UnsafeCell` slots.

- Capacity must be a non-zero power of two.
- `push` returns the value back when full; `pop` returns `None` when empty.
- No allocation after construction, no locks.
- Drops exactly the items currently held.

## Run

```sh
cd rust/projects/lockfree-spsc-queue
cargo test --offline
```
