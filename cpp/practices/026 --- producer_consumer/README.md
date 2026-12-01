# 026 · Producer/consumer pipeline with per-request replies

Producers hand requests to a bounded queue, `n` workers consume them, and each request carries its
own reply channel back to the producer. The queue mechanics are the easy half; the half worth
practising is what happens to a *request* when the handler throws, when the queue is full, and when
the pipeline shuts down mid-flight.

## Problem

- `RequestPipeline(workers, capacity, handler)` starts `workers` consumer threads over a queue that
  holds at most `capacity` requests.
- `submit(id)` returns `std::future<Response>`; when the queue is full it blocks (backpressure)
  rather than growing without bound.
- After `shutdown()` no new request is accepted: `submit` returns `std::nullopt` instead of blocking
  forever or handing out a future nobody will satisfy.
- Requests already queued when `shutdown()` is called are still processed — the workers see
  "closed and empty" only after they have drained the queue.
- A handler that throws produces a `Response` with `failed = true` and the exception message, so the
  caller learns *what* went wrong instead of seeing `broken_promise`.
- `max_queue_depth()` reports the largest queue depth ever observed, which makes "the queue stayed
  within capacity" a testable claim.

## Interface

```cpp
struct Response {
    int request_id;
    unsigned worker;      // which consumer answered
    std::string payload;
    bool failed;          // true  => payload is the handler's exception message
};

class Request {                                   // move-only: it owns a std::promise
public:
    Request(int id, std::promise<Response> reply);
    int id() const noexcept;
    void reply(Response response);                // called exactly once, by one worker
};

using Handler = std::function<std::string(int request_id, unsigned worker)>;

class RequestPipeline {
public:
    RequestPipeline(unsigned workers, std::size_t capacity, Handler handler);  // throws on 0/0
    ~RequestPipeline();                           // shutdown() + join()

    std::optional<std::future<Response>> submit(int request_id);  // blocks while full
    void shutdown();                              // idempotent: stop accepting, then drain
    void join();

    std::size_t processed()        const noexcept;
    std::size_t max_queue_depth()  const noexcept;
    std::size_t queued()           const;
    std::size_t capacity()         const noexcept;
    std::size_t worker_count()     const noexcept;
    bool        shutting_down()    const;
};
```

## Why this design

1. **The reply channel travels inside the request.** `Request` owns a `std::promise<Response>`, so
   the worker that happens to pick the request up satisfies the producer's future directly. No
   results queue, no correlation table, no request-id matching by hand — the three things that
   usually go wrong in a hand-rolled producer/consumer reply path.
2. **`Request` is move-only, and that is the safety property.** A `std::promise` cannot be copied,
   so the queue cannot accidentally duplicate a request, so "each request is answered exactly once"
   is enforced by the type system rather than by discipline.
3. **A throwing handler answers with a failure.** If the exception were allowed to escape,
   `Request::~Request` would destroy an unsatisfied promise and the caller would get
   `future_error: broken_promise` — an error that means "the system shut down", for what is really
   "your handler has a bug". Catching it in `worker_loop` keeps the diagnosis attached to the
   request.
4. **Backpressure, not an unbounded buffer.** `submit` waits on `not_full_` while
   `queue_.size() == capacity_`. Overload therefore shows up as a blocked producer with a readable
   stack, rather than as an OOM after ten minutes of quiet growth.
5. **`shutdown()` closes; it does not cancel.** Setting `shutting_down_` makes `take()` return
   `nullopt` only once the queue is *empty*, so the drain is a property of the exit condition. This
   is the shape `examples/request_queue.cpp` already had — the seed got this right, and it is worth
   copying rather than rediscovering.
6. **Both sides are woken on shutdown.** `not_empty_.notify_all()` lets all parked workers
   re-evaluate and see `nullopt`; `not_full_.notify_all()` releases any producer stuck in
   `submit`, which then returns `std::nullopt`. Notifying only one of the two is the classic way to
   hang a shutdown forever.
7. **`notify_one` for work, `notify_all` for shutdown.** One item was pushed, so one worker is
   enough — waking four for one request is the thundering-herd bug. A state change that invalidates
   everybody's predicate needs everybody.
8. **The depth is measured, not assumed.** `note_depth` is the CAS-max retry loop from item 023
   applied to "remember the largest value"; it is the only reason the capacity test can assert
   something about a run that has already finished.
9. **The handler is injected.** Hard-coding a `sleep_for` (as the seed does) makes every test a
   timing test. With a `Handler` the tests can park all workers on a `shared_future` gate and get
   exact, sleep-free assertions about how work is distributed and how deep the queue gets.
10. **`workers_` is joined in `join()` and called by both `shutdown()`-ing users and the
    destructor.** `join()` guards `joinable()` so a second call is harmless, and the destructor
    always runs `shutdown()` first — a `std::thread` member that is still joinable at destruction
    terminates the process.
11. **Zero workers or zero capacity throws.** A zero-worker pipeline accepts requests it can never
    answer and blocks the producer on a queue that will never drain; a zero-capacity one deadlocks
    on the very first submit. Both are constructor-time errors.

## Complexity

| operation | cost |
|---|---|
| `submit` | one mutex acquire + one `std::promise` shared state allocation; blocks while the queue is full |
| `take` | one mutex acquire per request; `not_full_.notify_one()` on the way out |
| `reply` | one shared-state write, then the waiting `future.get()` wakes |
| handler | runs outside the lock, `workers` handlers in parallel |
| `shutdown` / `join` | O(queued) work already accepted, then one join per worker |
| memory | `capacity` request slots (a promise handle + an `int` each) + `workers` thread stacks + one shared state per outstanding future |

The lock is held only for the queue splice, never for the handler, which is what keeps `capacity` a
bound on *memory* rather than a bound on *concurrency*. The `max_queue_depth` update sits outside the
lock on purpose: it is a CAS loop on an atomic, so the depth measurement never becomes a contention
point of its own.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Replies collected from a results queue instead of the request | producers must poll, and one dropped request silently starves its caller | `test_every_request_gets_its_own_response` (each id answered exactly once) |
| Letting a handler exception escape `worker_loop` | `std::terminate`, or the promise dies with the request → `broken_promise` | `test_a_failing_handler_still_replies` (`failed == true`, payload is the handler's message) |
| `not_full_.notify_all()` missing on shutdown | a producer blocked in `submit` never wakes; ctest reports a timeout | `test_shutdown_refuses_new_requests` (returns `nullopt` after `shutdown()`) |
| `notify_one` instead of `notify_all` on shutdown | some parked workers sleep forever, `join()` never returns | `test_shutdown_drains_in_flight_work` (all 50 answered, queue empty) |
| Exiting workers on the shutdown flag without checking for remaining work | `broken_promise` for requests that were already accepted | `test_shutdown_drains_in_flight_work` |
| `capacity` not enforced in `submit` | unbounded growth; the failure is OOM, not an assertion | `test_backpressure_bounds_the_queue` (`max_queue_depth() <= capacity()`) |
| Answering with the *worker's* id instead of the request's | the caller cannot tell which answer belongs to which request | `test_every_request_gets_its_own_response` (payload must name its own id) |
| Copying `Request` into the queue | does not compile — which is the point: a copied promise would let two workers answer one future | build failure, by design |
| Handlers run while holding the queue lock | throughput collapses to one request at a time, and a blocking handler deadlocks `submit` | `test_work_is_spread_across_all_workers` (four workers inside handlers simultaneously) |
| Zero workers accepted | every future stays pending forever | `test_zero_workers_is_rejected` |

## Drills

**D02 · `std::future` / `std::promise` / `packaged_task`.** This item is the `promise`-as-a-member
case the drill covers: the promise is created by the producer, stored in the request, and satisfied
by a different thread. It also exercises the drill's "exception through the future" contrast —
here the exception is deliberately *not* routed through the shared state but into the `Response`, so
the two mechanisms can be compared side by side.

**X08 · Thread testing.** All assertions are exact: 200 requests answered once each, 4 workers all
observed inside the handler at once, 50 requests drained after shutdown, `max_queue_depth() <=
2`. The two gates (`std::promise<void>` + `shared_future`) are what replace `sleep_for`: a worker
cannot proceed until the test says so, and the test cannot proceed until the workers say so, with a
bounded spin so a regression fails instead of hanging ctest.

## Provenance

Seeded from `examples/request_queue.cpp` — the two condition variables, the `shutting_down` flag and
the "exit only when the queue is empty" condition come straight from it. Added for this item: the
per-request `std::promise` reply channel, `submit` returning `std::nullopt` after shutdown, the
injected `Handler`, the CAS-max peak-depth metric, and the handler-exception path that turns a bug
into a `Response` instead of a `broken_promise`.
