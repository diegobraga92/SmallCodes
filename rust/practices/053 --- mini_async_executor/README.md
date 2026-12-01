# 053 · Mini async executor

A `Future` is a state machine with one method. This item is the executor around it: a ready queue, a `Waker` that
re-queues its own task, and `block_on` — with no dependencies and **no `unsafe`**.

## Problem

- `block_on(future) -> F::Output` — the primitive: poll, `park` on `Pending`, `unpark` from the waker.
- `Executor::spawn(future)` — hands a `Future<Output = ()> + Send + 'static` to the ready queue.
- `Executor::run_until_idle() -> usize` — polls every ready task until none are ready; returns the poll count.
- `Executor::pending()` / `scheduled()` — queue depth and total schedules, so a forgetful future is observable.
- `YieldOnce` — a future that is `Pending` exactly once and wakes itself.

## Interface

```rust
pub fn block_on<F: Future>(future: F) -> F::Output;
pub struct Executor { /* Arc<ReadyQueue> */ }
impl Executor {
    fn new() -> Self;
    fn spawn<F: Future<Output = ()> + Send + 'static>(&self, future: F);
    fn pending(&self) -> usize;
    fn scheduled(&self) -> usize;
    fn run_until_idle(&self) -> usize;
}
pub struct YieldOnce { yielded: bool }  // impl Future<Output = ()>
```

Internals: `Task { future: Mutex<Option<BoxFuture>>, queue: Arc<ReadyQueue> }` and
`impl Wake for TaskWaker { task: Arc<Task> }`.

## Why this design

1. **`std::task::Wake` instead of a hand-written `RawWakerVTable`.** The textbook executor writes four `unsafe` fns
   whose `clone`/`wake`/`drop` must keep an `Arc` refcount exact; one missing `Arc::increment_strong_count` is a
   use-after-free that tests catch only by luck. `Wake` takes `Arc<Self>` and lets the compiler own the refcounts, so
   the interesting bug becomes testable instead of fatal — `a_waker_clone_still_wakes` drops the original waker and
   shows the clone still schedules the task.
2. **The future lives in `Option`, and `Ready` leaves `None`.** A future that wakes itself before returning `Pending`
   is queued twice; the duplicate entry then finds `None` and does nothing. Without the slot, the second poll hits a
   completed future, which is a contract violation that most real futures treat as `panic!`. Pinned by
   `a_self_wake_does_not_double_poll` (two wakes, two polls, never three).
3. **`block_on` is `pin!` + `park`/`unpark`, and that is the whole trick.** `thread::park` remembers an `unpark` that
   arrives before the `park`, so the "wake before we sleep" race needs no flag of our own — the demo and
   `block_on_waits_for_another_thread_without_sleeping` both rely on it, and neither sleeps.
4. **The queue is behind a `Mutex`, because a waker fires on other threads.** That is *why* `Waker: Send + Sync`:
   the reactor thread that owns the socket does not own the task. `a_wake_from_another_thread_is_picked_up` takes the
   task's waker, moves it to a spawned thread, wakes there, and asserts the queue depth went from 0 to 1.
5. **`run_until_idle` returns instead of blocking, and the README says so.** There is no reactor here, so a future
   waiting on one would sit in `Pending` forever; a production executor blocks on a `Condvar` when the queue is empty
   (item `052` builds exactly that supervisor). Returning is the honest behaviour for a teaching executor; blocking
   would turn "the test forgot to wake" into "the test hangs".
6. **`scheduled()` exists for diagnosis, not decoration.** A `Pending` future that forgets to wake is invisible: the
   task simply never re-appears. Counting *schedules* (not polls) turns that silent stall into a number a test can
   assert on — `a_yield_costs_exactly_one_extra_poll` pins `polls == 3` and `scheduled == 3`.

## Complexity

| operation | time | space |
|---|---|---|
| `block_on` | one poll per wake; `park` while idle (no spinning) | O(1) beyond the future |
| `spawn` | O(1) — one `Box::pin` + one queue push | O(1) per task |
| `run_until_idle` | O(polls + drains); each drain is O(ready) | O(ready) once, for the batch |
| `YieldOnce` | 2 polls | O(1) |

The batch drain (`queue.drain(..).collect()` then poll) is deliberate: polling while holding the queue lock would let a
self-waking future re-enter the queue under the same lock, and a waker firing on another thread would block for the
duration of a poll.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Hand-written `RawWakerVTable` with a wrong `clone` | use-after-free when a clone outlives the original | `Wake` instead; `a_waker_clone_still_wakes` |
| Polling a completed future | `panic!` inside a real future ("polled after completion") | the `Option` slot; `a_self_wake_does_not_double_poll` |
| `unpark` before `park` dropped on the floor | the task sleeps forever after a wake | `thread::park`'s own token; `block_on_waits_for_another_thread_without_sleeping` |
| A single-threaded queue (`Rc<RefCell<..>>`) | a wake from a reactor thread cannot be expressed at all | `Arc<Mutex<..>>`; `a_wake_from_another_thread_is_picked_up` |
| Polling while holding the queue lock | a self-wake re-enters under the same lock; other threads block | the batch drain |
| `run_until_idle` blocking on an empty queue | a forgotten wake hangs the test suite instead of failing it | it returns; the demo prints "the loop gives up" |
| Never dropping the completed future | captured resources leak until the executor dies | `*slot = None`; `a_completed_future_is_dropped_exactly_once` |

## Follow-ups

- **A real reactor.** `mio`/`epoll` + a `Waker` per registered interest is the missing half: this executor can run a
  future that wakes itself and one that is woken from another thread, but nothing turns a file descriptor into a wake.
  Not in the offline cache, so `park_until` + a thread stands in for it.
- **Blocking instead of spinning on idle** — a `Condvar` signalled by `schedule()` (compare item `052`'s supervisor,
  which is the same shape).
- **Multi-threaded stealing queue** — crossbeam's `Injector`/`Stealer`; the `Arc<Mutex<VecDeque>>` here serialises
  every wake on one lock, which is exactly what a work-stealing pool exists to avoid.
- **`JoinHandle` and cancellation.** `spawn` returns nothing, so a caller cannot await a task or drop it. A `JoinHandle`
  needs the output to be stored in the task, and cancellation needs a slot the executor checks before polling — item
  `052`'s `stopping` flag is the same idea at a coarser granularity.
- **Miri.** The whole crate is safe Rust, so Miri has nothing to say here — which is itself the argument for `Wake`
  over `RawWaker`.

## Drills

**P01 · Futures and poll; X08 · What `unsafe` is really for.** Exercise: implement a second `Ready`-capable future that
returns `Poll::Ready` on the *first* poll and assert `scheduled() == 1`; then write the same executor with
`RawWakerVTable` and delete the `Arc::clone` inside `clone` — watch `a_waker_clone_still_wakes` fail as a crash instead
of an assertion, which is the difference between this item's design and the textbook's.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The pattern is the "async book"
executor; what this item adds is the deliberate departures — `Wake` instead of `RawWaker`, the `Option` slot that makes
the double-poll bug testable, the batch drain, the schedule counter, and the eight tests, including the cross-thread
wake and the drop-once check. Written for this item.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
