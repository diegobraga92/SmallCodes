# 028 · Timer heap scheduler

One thread, a min-heap of **absolute** deadlines, and `wait_until` instead of `wait_for`. Timers fire
once or at a fixed rate, `cancel` is O(1), a repeating timer may cancel itself, and a callback that
throws is counted instead of killing the thread that owns every future timer.

## Problem

- `schedule(delay, fn)` runs `fn` once, no earlier than `delay` from the call, and returns a `TimerId`.
- `schedule_at(deadline, fn)` does the same for an absolute `steady_clock::time_point`;
  `schedule_every(interval, fn)` repeats at a fixed rate until cancelled.
- Timers must fire in deadline order regardless of the order they were scheduled in, and a timer must
  never fire *before* its deadline.
- `cancel(id)` returns `false` for an id that already fired or was already cancelled, and `true` once.
  It must work from inside a callback (a heartbeat stopping itself).
- A callback runs with no lock held, so it may `schedule`, `cancel`, or `stop`.
- A callback that throws is counted in `failures()`; the scheduler thread survives and later timers
  still fire.
- A repeating timer keeps a fixed phase: it never runs faster than its interval, and missed ticks are
  collapsed rather than replayed.
- `stop()` discards pending timers, joins the thread, and is idempotent; scheduling after `stop()`
  throws instead of accepting a timer that can never run.

## Interface

```cpp
using Clock   = std::chrono::steady_clock;
using TimerId = std::uint64_t;                     // monotonic, never reused

class TimerScheduler {
public:
    using Callback = std::function<void()>;

    TimerScheduler();                              // starts the timer thread
    ~TimerScheduler();                             // stop()
    // non-copyable, non-movable

    TimerId schedule(std::chrono::milliseconds delay, Callback fn);
    TimerId schedule_at(Clock::time_point due, Callback fn);
    TimerId schedule_every(std::chrono::milliseconds interval, Callback fn);

    bool cancel(TimerId id);                       // O(1), idempotent
    void stop();                                   // discards pending timers, joins

    std::uint64_t fired() const;
    std::uint64_t failures() const;                // callbacks that threw
    std::uint64_t cancelled() const;
    std::size_t   pending() const;                 // heap slots, incl. cancelled-not-yet-due
    bool          stopping() const;
};
```

## Why this design

1. **Absolute deadlines plus `wait_until` is the whole fix.** `examples/watchdog.cpp` waits with
   `cv_.wait_for(lock, timeout)` and then re-derives what happened; every spurious wake-up and every
   slightly-late return restarts the clock, so the "timeout" drifts outward without bound. Storing
   `time_point`s and calling `cv_.wait_until(lock, due)` makes lateness a one-shot measurement: the
   deadline is a fixed point, a spurious wake-up just re-runs the loop, and the test asserts
   `fired_at >= due` — never early, never drifting.
2. **A `priority_queue` with an inverted comparator.** `std::priority_queue` is a max-heap, so
   `LaterFirst` returns `left.due > right.due` and the top is the *earliest* deadline. `push`/`pop`
   are O(log n) and the container never needs a search: the next timer is always `top()`.
3. **`cancel` is lazy, and the cost is documented rather than hidden.** Erasing an arbitrary element
   from a binary heap is O(n) — the element's index is unknown — and the alternative (a per-timer
   iterator into a `std::multiset`) buys O(log n) cancel at the price of an extra node per timer and a
   second ordering to keep consistent. Marking the id in a set and skipping the entry when it surfaces
   costs O(1) at cancel time, one extra heap slot until the deadline arrives, and makes `pending()`
   explicitly "slots, including cancelled ones". The test asserts exactly that intermediate state.
4. **The cancelled set is drained by the timer thread itself.** `Entry` is popped before it is tested,
   so a cancelled timer's slot disappears at its original deadline; there is no background sweep and no
   second container that must be kept in sync with the heap.
5. **Ids are monotonic and never reused, so there is no ABA.** A recycled id would let a stale
   `TimerId` from a cancelled timer cancel a newer, unrelated one — and that bug reproduces about once
   in ten thousand runs. `next_id_++` under the lock removes the class of bug for one integer.
6. **`cancel` takes the lock, then `notify_all()`.** The cancelled entry may be the very one the thread
   is sleeping on, and the thread must wake to skip it; without the notify, `pending()` would stay
   non-zero until the original deadline. It is a wasted wake-up in the common case and a correctness
   requirement in this one.
7. **Callbacks run unlocked, and their exceptions are counted.** The scheduler thread holds the only
   mutex in the class, so running user code under it would make every `schedule`/`cancel` from inside a
   callback a self-deadlock. Catching is the *opposite* policy from item 027 and deliberately so: a
   publish has a caller to throw at, a timer callback does not, and a thread that dies takes every
   future timer with it. The failure lands in `failures()` where a test can see it.
8. **`Entry` is copied out of the heap before the callback runs.** The entry must stay alive while the
   lock is released and the heap must stay structurally valid; `Entry entry = heap_.top(); heap_.pop();`
   gives both for the price of one `std::function` copy, and leaves the callback free to `push` onto the
   same heap it was taken from.
9. **Repeating timers re-arm at `due + interval`, not `now + interval`.** Fixed rate, not fixed delay:
   a callback that overruns its slot by 2 ms does not shift the whole schedule by 2 ms per tick. When
   the drift exceeds a whole interval the catch-up is *collapsed* — `due = now + interval` — because
   replaying the missed ticks back to back is how a heartbeat becomes a storm.
10. **`stop()` clears the heap instead of draining it.** A queued job in item 025 is accepted work with
    a future the caller will `get()`; a pending timer is only an intent. Discarding makes `stop()`
    bounded (no waiting for a 30-second timer), and it is safe precisely because `fired()`/`pending()`
    report what happened. The flag is also what makes a second `stop()` a no-op rather than a second
    `join()`.
11. **`schedule` after `stop()` throws `std::logic_error`.** The alternative is accepting a timer that
    silently never runs — the same "future nobody will satisfy" trap that item 025 refuses at the pool
    boundary. An empty callback and a zero-interval repeat throw `std::invalid_argument` for the same
    reason: fail at the call, not at the deadline.

## Complexity

| operation | cost |
|---|---|
| `schedule` / `schedule_at` / `schedule_every` | one lock + one heap `push` = O(log n) + `notify_all` |
| the timer thread's wait | O(1) to read `top()`, `wait_until` until that deadline, re-read after every wake-up |
| fire one timer | one `pop` = O(log n), then the callback runs unlocked |
| `cancel` | O(1): one set insert; the heap slot is reclaimed at its deadline |
| `fired` / `failures` / `cancelled` / `pending` / `stopping` | O(1) under the lock |
| `stop` | O(n) to destroy the heap, then one `join` |
| memory | one heap slot per pending timer (`time_point` + id + interval + `std::function`), plus one id per cancelled-but-not-yet-due timer |

The structures that would change at scale are named rather than assumed away: a timing wheel (hashed
or bucketed) gives O(1) insert and fire for millisecond-granularity timers, and a vector of slots per
deadline bucket is what real event loops use once `n` reaches the hundreds of thousands. The heap is
the version whose invariants fit on one screen, and `time_point` ordering makes it exact.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `wait_for(delay)` in a loop instead of `wait_until(due)` | every wake-up pushes the deadline later; timers fire steadily later than asked | `test_timer_never_fires_early` (timestamp `>= due`, not "roughly due") |
| Waiting on the *newest* timer rather than the earliest | short timers fire late, long ones on time | `test_timers_fire_in_deadline_order` (25/55/90 ms inserted out of order) |
| Eager `cancel` that erases the heap element | O(n) cancel, and the comparator has to be re-run over a mutated container | `test_cancel_before_deadline_skips_the_callback` (`pending()` stays ≥ 1, then reaches 0) |
| `cancel` without `notify_all` | a cancelled timer keeps the thread asleep until its old deadline; `pending()` never reaches 0 | `test_cancel_before_deadline_skips_the_callback` (waits for `pending() == 0`) |
| Reusing timer ids | a stale id cancels an unrelated live timer; rare and unreproducible | `check(!scheduler.cancel(id), …)` after the timer has fired |
| Running the callback while holding the lock | cancel-from-inside deadlocks; ctest reports a timeout | `test_cancel_from_inside_the_callback` |
| Letting a callback exception escape the thread | `std::terminate`; every future timer is lost with the thread | `test_throwing_callback_is_counted_and_the_scheduler_survives` (a later timer still fires) |
| Re-arming at `now + interval` | the phase drifts by the callback's own runtime; a 10 ms heartbeat becomes 12 ms | `test_repeating_timer_keeps_its_rate` (tick *n* ≥ `start + (n+1)·interval`) |
| Replaying missed ticks | after a stall the timer fires back to back | the same test: `due = now + interval` collapses them, and a storm would show as a span well under `4·interval` |
| Draining timers on `stop()` | shutdown blocks for the longest pending deadline | `test_stop_discards_pending_timers` (two 30-second timers, `stop()` returns at once) |
| Accepting `schedule` after `stop()` | a timer that can never fire, reported as success | `test_scheduling_after_stop_is_refused` |
| A scheduler destroyed while a callback still runs | use-after-free on the timer thread | not testable without UB; `~TimerScheduler` calls `stop()`, which joins before any member dies |

## Drills

**X08 · Concurrency hardening.** This item exercises the half of the drill the queue items do not: the
condition-variable protocol under a *deadline*. `14_threads.cpp` and `31_advanced_concurrency.cpp` build
queues with predicate loops; here the predicate is replaced by an absolute `time_point`, which is the
case where `wait_until` and `wait_for` are genuinely different, and where a missing `notify` (in
`cancel`) shows up as a stuck counter rather than a hang. The break step maps one to one: deleting
`cv_.notify_all()` from `cancel` is a lost wake-up that `test_cancel_before_deadline_skips_the_callback`
catches, and swapping `wait_until` for `wait_for` inside the loop reproduces the watchdog's drift that
`test_timer_never_fires_early` pins. TSan stays clean because every touch of the heap, the id sets and
the counters happens under the single mutex; the deliberate gap TSan *cannot* see is the timing claim
itself — which is why "never early" and "fixed rate" are written as inequalities with generous bounds
rather than exact millisecond values.

## Provenance

Seeded from `examples/watchdog.cpp` (one thread, `wait_for`, an atomic `running` flag, a `pet()` that
re-arms) and `examples/Performance/monitor_cv_adv.cpp` (the `BoundedBuffer` monitor: mutex +
`condition_variable` + predicate wait). The watchdog supplies the thread lifecycle and the drift bug;
the monitor supplies the wait/notify discipline but is shaped around a buffer, so neither of them has a
deadline. Written for this item: the absolute-deadline heap, `LaterFirst`, monotonic `TimerId`s, lazy
cancellation with a set drained by the fire path, fixed-rate re-arming with tick collapse, the
counted-exception policy, and `stop()` as discard-plus-join — plus the nine tests that pin each one.
