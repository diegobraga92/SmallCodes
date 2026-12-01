# 025 · Thread pool with result propagation

A fixed set of worker threads over a bounded job queue, where `submit` returns a `std::future` that
carries the result *or* the exception back to the caller. The interesting parts are not the threads:
they are the move-only `packaged_task` in a copyable job slot, and a shutdown that drains instead of
discarding.

## Problem

- `ThreadPool(n)` starts `n` workers.
- `submit(fn)` queues `fn`, never blocks while the backlog has room, and returns
  `std::future<invoke_result_t<fn>>`.
- A task that throws must deliver the exception to `future.get()`, not kill a worker.
- `stop()` (and the destructor) must let queued work finish, then join. After `stop()`, `submit`
  fails loudly instead of returning a future nobody will ever satisfy.

## Interface

```cpp
using Job = std::function<void()>;

class JobQueue {                                  // bounded, closeable
    void push(Job job);                           // blocks while full; throws once closed
    std::optional<Job> pop();                     // blocks while empty; nullopt == closed + drained
    void close();
    std::size_t size() const;
};

class ThreadPool {
public:
    explicit ThreadPool(unsigned workers, std::size_t capacity = 64);

    template <class F>
    std::future<std::invoke_result_t<std::decay_t<F>>> submit(F&& fn);

    void stop();                                  // idempotent; also run by ~ThreadPool
    std::size_t worker_count() const noexcept;
    std::size_t backlog() const;
    bool stopped() const noexcept;
};
```

## Why this design

1. **`packaged_task` + `shared_ptr` is the only shape that supports both.** The queue stores a
   copyable `std::function<void()>`; `std::packaged_task` is move-only. Wrapping it in a
   `shared_ptr` gives the queue a copyable handle whose pointee is moved exactly once, and it lets
   the submitted callable itself be move-only — `submit([p = std::make_unique<int>(42)] { … })`
   compiles.
2. **The future is taken before the job is queued.** Trivial for `packaged_task`, essential if the
   same code is ever ported to `std::promise`: `get_future()` after the producer has run is a
   race-shaped bug that `promise` diagnoses at run time. Writing the safe order once is cheaper than
   remembering which of the two types tolerates the other order.
3. **The task's exception is the future's payload.** `packaged_task::operator()` catches and stores
   it, so a failing task cannot unwind through `worker_loop`. A worker dying would silently reduce
   the pool to `N-1` threads — a capacity bug that shows up weeks later as throughput.
4. **`worker_loop` still has a `try`/`catch(...)`.** Not because `packaged_task` needs it, but
   because the queue's element type allows any `Job`, and a raw throwing job must not take the
   process down through `std::terminate` in a thread's top-level function.
5. **Shutdown drains.** `stop()` closes the queue, which makes the workers see "closed and no more
   items" only after they have emptied it. Futures for work in flight stay satisfiable;
   `broken_promise` only appears if the pool is destroyed without draining, which this design makes
   impossible.
6. **`stop()` is idempotent through an atomic exchange.** Both the destructor and an explicit caller
   can call it, in either order; the loser returns immediately instead of double-joining (which is
   undefined behaviour) or joining a detach-less thread twice.
7. **`~ThreadPool()` calls `stop()`, because a `std::thread` member that is still joinable
   terminates the process.** Owning threads means owning their join; the alternative — a
   `detach()` — leaves workers reading `this` after the pool is gone.
8. **A bounded backlog turns overload into backpressure.** `capacity = 64` means the 65th pending
   submit blocks its caller. That is a visible, stack-traceable symptom, unlike the OOM that an
   unbounded queue produces on a slow consumer. The cost, stated plainly: a submitter can block, so
   the pool must not be called *from* its own workers with a blocked queue.
9. **`submit` throws after `stop()` rather than returning a future that never becomes ready.** The
   alternatives are both worse: a silently pending future deadlocks the caller, and an exception
   inside the future hides a shutdown mistake inside task-handling code.
10. **`unsigned workers` and an `invalid_argument` for zero.** A zero-worker pool accepts jobs and
    runs none, which is indistinguishable from an infinite hang; the constructor is the cheapest
    place to say so.
11. **`backlog()` is diagnostic, not control.** It locks the queue for a moment and reports the
    depth; it is not a backpressure API, and the tests use it only after the pools are idle so that
    the assertion cannot race.

## Complexity

| operation | cost |
|---|---|
| `submit` | one atomic (queue lock) + one `shared_ptr` allocation + one `packaged_task` allocation; blocks only when the backlog is full |
| task dispatch | one mutex acquire per job, `n` jobs in parallel across workers |
| `future.get()` | blocks until the shared state is ready; O(1) afterwards |
| `stop()` | O(backlog) work already queued, then one join per worker |
| memory | `capacity` job slots (2 pointers each) + one heap block per in-flight `packaged_task` |

The per-task allocation is the honest cost of the `packaged_task` shape; `std::move_only_function`
in a move-only queue slot removes it, at the price of hand-writing type erasure on C++23's
`move_only_function` — a trade worth naming, not worth making for a teaching pool.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Storing `packaged_task` directly in `std::function` | does not compile: the job type must be copyable | `test_move_only_state_can_be_captured` (the shared_ptr bridge is what makes it compile) |
| Storing a *copy* of the `packaged_task` in each lambda copy | `future_error: already retrieved` when the second copy runs | `test_results_come_back` (one future per submit, all satisfied) |
| Letting a task's exception escape the worker | `std::terminate` from a thread's top-level function, or a lost worker | `test_exceptions_reach_the_caller` plus the follow-up submit that must still succeed |
| Killing workers instead of draining on `stop` | `future_error: broken promise` from a future that was already handed out | `test_stop_drains_pending_work` (sum must be 190, not an exception) |
| Detaching workers in the destructor | a worker touching a destroyed pool — ASan reports the use-after-free | not testable without UB; `test_destructor_drains_and_joins` pins the drain half |
| Joining twice (`stop()` then destructor without the atomic guard) | `std::system_error: invalid argument` from `join` | `test_stop_drains_pending_work` calls `stop()` twice |
| Returning a default future after shutdown | `get()` blocks forever; ctest reports a timeout rather than a failure | `test_stop_drains_pending_work`, "submitting after stop() is refused" |
| Unbounded queue | no test can catch it: the failure is OOM under load | design choice, stated in the class comment |
| A zero-worker pool | every future stays pending forever | `test_zero_workers_is_rejected` |

## Drills

**D02 · `std::future` / `std::promise` / `packaged_task`.** The item exercises all three layers the
drill covers: `packaged_task` as the submitted unit, its shared state as the result transport, and
`future::get` as the single synchronisation point — including the drill's "exception travels through
the future" case, which is the part people forget when they hand-roll a queue of `std::function`s.

**X08 · Thread testing.** Every test joins (or explicitly `stop`s) before asserting, and every
assertion is an exact value: the sum of 1..100 squares, a count of 500 tasks, a rethrown message, a
drained sum of 190. Nothing sleeps and nothing measures elapsed time; `test_submit_is_thread_safe...`
gets its determinism from each producer summing its own futures.

## Provenance

Seeded from `examples/thread_pool.cpp`. That file already has the worker vector and a
`std::queue<std::function<void()>>`; what it lacks is the bounded queue with backpressure, the
`stop()`/drain protocol, and the guarantee that `submit` after shutdown is refused — those, plus the
exact-once and exception tests, are written for this item.
