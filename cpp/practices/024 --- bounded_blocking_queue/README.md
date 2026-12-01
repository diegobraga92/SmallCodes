# 024 · Bounded blocking queue

A producer/consumer queue that cannot lose an item and cannot hang. The two seeded versions in this
repo (`examples/thread_queue.cpp`, `examples/Performance/queue_thread_safe.cpp`) are unbounded and
one of them cannot be shut down; this item is the bounded, two-condition-variable, drain-on-close
version, with the failure modes turned into tests.

## Problem

N producers, M consumers, one queue with a fixed capacity.

- `push` blocks while the queue is full; `pop` blocks while it is empty.
- `close()` means "no more items will be pushed". Consumers still receive everything already queued
  and only then see the end.
- Shutdown must never hang: closing wakes every producer and every consumer, wherever they are
  waiting.
- With four producers of 400 distinct items each and three consumers, every item is delivered
  **exactly once**, and each consumer sees every producer's items in the order that producer
  submitted them.

## Interface

```cpp
template <class T>
class BoundedQueue {
public:
    explicit BoundedQueue(std::size_t capacity);        // throws std::invalid_argument on 0

    bool push(T value);                                  // blocks; false == closed
    std::optional<T> pop();                              // blocks; nullopt == closed and drained
    bool try_push(T value);                              // never blocks; false == full or closed
    std::optional<T> try_pop();                          // never blocks
    template <class Rep, class Period>
    bool push_for(T value, std::chrono::duration<Rep, Period> timeout);

    void close();                                        // idempotent, wakes both sides
    bool closed() const;
    std::size_t size() const;
    std::size_t capacity() const noexcept;
};

template <class T>
std::vector<T> drain(BoundedQueue<T>& queue);            // pops until the end is reported
```

## Why this design

1. **Two condition variables, one per direction.** `not_empty_` is waited on by consumers and
   notified by pushes; `not_full_` is waited on by producers and notified by pops. A single
   `cond_` (as in both seeds) works only while the queue is unbounded, because then no producer ever
   waits: `notify_one` on a `cond_` that both sides wait on wakes an arbitrary waiter, which may be
   the side that cannot make progress.
2. **Every wait is a predicate wait, and every predicate mentions `closed_`.** Spurious wakeups and
   notifications that arrive before the wait are both legal; the predicate re-checks the state under
   the mutex so neither can matter. `wait(lock, pred)` is the whole correctness argument, and it is
   why there is no `if` around any wait in this file.
3. **Predicates are also how close propagates.** `closed_ || queue_.size() < capacity_` and
   `closed_ || !queue_.empty()` mean a close looks like "room appeared" and "an item appeared" to a
   sleeping thread. The thread wakes, re-evaluates, and takes the closed branch — no special-case
   wake-up path, no second flag to poll.
4. **`pop()` drains before it reports the end.** After `close()`, a `pop()` on a non-empty queue
   returns items; `nullopt` means "closed **and** empty". The alternative — `if (closed_) return
   nullopt` first — silently drops the tail on shutdown, which is the kind of data loss nobody
   notices until a batch job loses its last records.
5. **`close()` notifies both conditions after unlocking.** Both `notify_all` calls are outside the
   `lock_guard` scope, so no woken thread immediately contends with the closer. `notify_all`, not
   `notify_one`, because every waiter must be released — with five blocked producers, waking one
   leaves four asleep forever.
6. **`push` returns `bool` instead of throwing on close.** A close during a push is an expected
   outcome of shutdown, not an error: the producer records "not accepted" and exits its loop. An
   exception on the shutdown path would have to be caught by every caller and would fire while a
   mutex is being released.
7. **`try_*` exists so that non-blocking callers are not forced to spawn a thread.** Backpressure
   policies ("drop the newest", "return 503") need a push that cannot block; that is `try_push`
   returning `false` on full, not a `push` with a zero timeout.
8. **`push_for` times out *and* fails fast after close.** The predicate is the same, so a close
   during the wait returns immediately rather than making the caller wait out the remaining
   timeout — which is exactly the shutdown latency bug in a naive `wait_for` that forgets `closed_`.
9. **The mutex guards the deque *and* the `closed_` flag.** They are one piece of state: "the queue
   is empty" is only meaningful together with "and it will not become non-empty". Splitting them
   into an atomic flag plus a locked deque reintroduces the double-checked-locking hole where a
   consumer sees `closed_` before the last item is visible.
10. **`size()` and `closed()` lock too.** They are diagnostics, and a racy `size()` would be a data
    race on the deque even if the value were only printed.
11. **Capacity 0 throws rather than clamps.** A zero-capacity queue accepts nothing and blocks its
    first producer forever; the constructor is the only place where that can be reported as what it
    is — a configuration error.
12. **`drain()` is the shutdown protocol written once.** Consumers call `while (auto item = q.pop())`
    in every example; having one function that does it removes the chance that a consumer forgets to
    stop on `nullopt` and spins on an empty closed queue.

## Complexity

| operation | cost |
|---|---|
| `push` / `pop`, uncontended | one lock/unlock plus one `deque` operation, O(1) amortised |
| `push` / `pop`, contended | a futex sleep and one wakeup, O(1) |
| `try_push` / `try_pop` | one lock attempt; `try_pop` on an empty queue is O(1) and never sleeps |
| `push_for` | as `push`, plus a timer: the timeout is O(1) but the wall time is the timeout |
| `close` | O(1) plus waking every waiter |
| memory | `capacity × sizeof(T)` for the queued items; the deque's block allocation is amortised |

The queue is the backpressure boundary, so the number that matters is the capacity, not the
per-operation cost: with capacity `C`, a slow consumer converts into a blocked producer after `C`
items, and the process memory stays bounded instead of growing with the producer's speed.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Notifying nothing on `pop` (the seeds' bug) | a blocked producer never wakes; the program hangs once the queue fills | `test_push_blocks_until_a_consumer_makes_room` |
| One condition variable for both sides | `notify_one` wakes the wrong side, so both sleep | `test_push_blocks_until_a_consumer_makes_room`, `test_close_wakes_a_waiting_producer` |
| `close()` notifying only consumers | shutdown hangs in a producer's `push` | `test_close_wakes_a_waiting_producer` |
| `if (closed_) return nullopt` before draining | the tail of the queue is silently dropped at shutdown | `test_close_drains_before_reporting_the_end` |
| A `wait` without `closed_` in the predicate | a blocked consumer is never released; ctest reports a timeout | `test_close_wakes_a_waiting_consumer` |
| `wait_for` whose predicate omits `closed_` | a timed push waits out the full timeout after shutdown | `test_timed_push_gives_up_when_full`, last assertion |
| Clamping capacity 0 to 1 | a "zero-capacity" queue silently buffers one item and the backpressure arithmetic is off by one forever | `test_capacity_zero_is_rejected` |
| Popping without removing the front | the same item is delivered twice, forever | `test_producers_and_consumers_lose_nothing` (`times_seen` must be all ones) |
| Notifying while holding the lock | correct, and every woken thread blocks again on the mutex we still hold | not observable in a test — the reason the code unlocks first |

Two assertions in the multi-threaded test are worth naming, because they are the ones that fail when
the queue is subtly wrong: `delivered == 1600` catches loss, and `times_seen[i] == 1` for every `i`
catches duplication — a lost item and a duplicated item both pass a naive "size" check.

## Drills

**X08 · Thread testing.** Every test joins before it asserts; the only time-dependent assertion is
`push_for` on a *full* queue, which must time out by construction rather than by a race. There is no
`sleep`, no "wait for the thread to start", and the multi-threaded test's expectations are exact
counts plus a per-consumer ordering property.

**P0 · Producer/consumer.** The 4-producers/3-consumers/1600-item test is the pattern's acceptance
case: correctness is the multiset (every value exactly once), and FIFO is checked **per producer** —
each consumer's copy of producer `p`'s items must be in the order `p` submitted them. Checking the
global sequence instead would be wrong, and it is wrong in a way that looks right: four independent
producers interleave freely, so a consumer legitimately sees `402` before `8`. A subsequence of a FIFO
queue inherits the queue's order; the whole sequence does not inherit a sort order.

## Provenance

Seeded from `examples/Performance/queue_thread_safe.cpp` and `examples/thread_queue.cpp`. Both are
kept as the *problem statement*: they are unbounded (no `capacity_`, no `not_full_`), so
`queue_thread_safe.cpp`'s "notify AFTER releasing the lock. Only one consumer, not all" comment is
correct for what it does, and `thread_queue.cpp`'s blocking `pop()` has no way to be released at all —
its `cond_.wait` predicate never sees a shutdown. Written for this item: the bound with its second
condition variable, `close()` with `notify_all` on both sides, drain-before-end semantics, `push_for`,
`try_push`/`try_pop`, and the exact-once multi-threaded test.
