# 035 · Circuit breaker

Three states, two thresholds, one lazy timer. `Closed` passes calls, `Open` refuses them without touching
the dependency, `HalfOpen` admits exactly one probe. The state machine is the design; the interesting part
is the four rules that keep it from either never opening or never recovering.

## Problem

- A breaker wraps one dependency and answers one question: `allow()` — may this call proceed?
- Consecutive failures cross `failure_threshold` → `Open`. A success in `Closed` clears the counter, so
  "three in a row" means three in a row, not three since process start.
- `Open` refuses everything until `reset_timeout` has elapsed *since it opened*. The transition out of
  `Open` is lazy: it happens inside `allow()`, on the first call after the window, not on a timer thread.
- `HalfOpen` admits **one** trial at a time (`trial_in_flight_`); every other caller is refused while the
  probe is outstanding. A successful trial counts toward `half_open_successes`, which closes the breaker;
  a failed trial re-opens it and restarts the window.
- `call(operation)` is the convenience path: it records `false` and exceptions automatically, rethrows
  after recording, and returns `false` *without running the operation* when the breaker is open.
- An impossible configuration (zero threshold, zero successes needed, negative window) throws
  `std::invalid_argument` at construction.

## Interface

```cpp
enum class BreakerState { Closed, Open, HalfOpen };
[[nodiscard]] constexpr std::string_view to_string(BreakerState) noexcept;

struct BreakerConfig {
    std::size_t failure_threshold = 3;
    std::size_t half_open_successes = 1;
    std::chrono::milliseconds reset_timeout{1000};
    void validate() const;                              // throws std::invalid_argument
};

class CircuitBreaker {
public:
    using TimePoint = std::chrono::steady_clock::time_point;
    using Now = std::function<TimePoint()>;             // injected, like items 028, 033 and 034

    CircuitBreaker(BreakerConfig config, Now now);

    [[nodiscard]] bool allow();                         // the only place Open -> HalfOpen happens
    void record_success();
    void record_failure();
    [[nodiscard]] bool call(const std::function<bool()>& operation);

    [[nodiscard]] BreakerState state() const noexcept;
    [[nodiscard]] std::size_t consecutive_failures() const noexcept;
    [[nodiscard]] std::size_t opens() const noexcept;
    [[nodiscard]] std::size_t rejected() const noexcept;
    [[nodiscard]] const BreakerConfig& config() const noexcept;
};
```

## Why this design

1. **The state is an `enum class`, and the transition table is the class.** `W02`'s point, applied: a
   scoped enum with an exhaustive `switch` makes every transition visible in one screen of code, and
   `-Wswitch` (inside `-Wall`) reports a state that a new enumerator forgot. A `State` subclass per state
   would let someone add a state without revisiting the four transitions that must know about it.
2. **Counting consecutive failures is a different metric from counting failures.** The first measures "the
   dependency is broken *now*"; the second measures "the dependency has been broken for a week". Only the
   first is a reason to stop calling: a service that fails once an hour forever should keep being called,
   and a breaker counting totals would eventually open on it and stay open.
3. **The timeout is lazy, and that is a feature.** No timer thread means no lifetime, no shutdown, and no
   "wake up to find there was no traffic" case: the check is `now - opened_at >= reset_timeout`, evaluated
   only when a caller asks. Item 028 needed a thread because a timer has to *fire*; a breaker only has to
   *answer*.
4. **`trial_in_flight_` is what stops the herd.** Without it, the millisecond the window closes, every
   queued request is admitted at once — the exact load spike a recovering dependency cannot take, and the
   breaker would then report "recovered" on one lucky response. One probe at a time is the whole point of
   the half-open state.
5. **Recovery needs `half_open_successes`, not one success.** Closing on a single probe is how a flapping
   dependency leaves a breaker oscillating between open and closed every second. Default 1, configurable,
   and the "two successes" test is the one that pins the difference.
6. **A failed trial re-opens *and restarts the window*.** Re-opening without touching `opened_at_` admits
   the next trial immediately, so the breaker degenerates into a retry loop with extra state. Both paths
   into `open()` set the timestamp, which is why the transition lives in one private function.
7. **`call()` exists because forgetting to record an outcome is the real defect.** Any design that requires
   a caller to remember `record_failure()` after every early return will eventually miss one, and the
   symptom is a breaker that never opens — the worst failure mode, because it is invisible. `call()`
   records `false`, records-and-rethrows exceptions, and refuses without invoking the operation when open.
8. **Not thread-safe, and stated rather than implied.** `allow()` and the matching `record_*()` are two
   calls that must be one critical section; a lock inside each method would not fix that, because a caller
   can still interleave two threads between them. The wrapper in `034` (a mutex around the whole object,
   with the combined operation) is the shape a shared breaker needs, and `SharedTokenBucket` there is the
   model.

## Complexity

| operation | cost |
|---|---|
| `allow()` | O(1): one clock read in `Open`/`HalfOpen`, none in `Closed` |
| `record_success()` / `record_failure()` | O(1) state update |
| `call()` | O(1) plus the operation's own cost; a rejected call costs no clock read and no operation |
| memory | one enum, one `time_point`, four counters, one `bool`, one `std::function` |
| transitions | at most one per call: `Closed→Open`, `Open→HalfOpen`, `HalfOpen→Open`, `HalfOpen→Closed` |

The injected clock makes the whole artefact run in microseconds:
`test_failure_in_half_open_reopens_and_restarts_the_timer` distinguishes "999 ms after the *failed trial*"
from "999 ms after the *first open*" without sleeping once.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Counting total instead of consecutive failures | a service that fails once an hour opens eventually and stays open | `test_a_success_resets_the_consecutive_counter` (2 failures, success, 2 failures, still closed) |
| A timer thread instead of a lazy check | a lifetime to manage, and a wake-up with no traffic | `test_open_breaker_rejects_until_the_reset_timeout` (999 ms refuses, 1000 ms admits) |
| No `trial_in_flight_` flag | the whole queue is admitted at once, and one lucky response declares recovery | `test_half_open_admits_one_trial_at_a_time` (three `allow()` calls, one `true`) |
| Closing on a single probe | a flapping dependency oscillates the breaker every second | `test_success_closes_the_breaker_after_the_configured_trials` (one of two leaves it half-open) |
| Re-opening without resetting the window | the breaker becomes a retry loop in disguise | `test_failure_in_half_open_reopens_and_restarts_the_timer` (999 ms after the trial fails) |
| Forgetting `record_failure()` on an error path | the breaker never opens, and nothing looks wrong | `test_call_records_outcomes_and_skips_the_operation_when_open` (`calls == 2` after three `call()`s) |
| Swallowing the operation's exception | the caller cannot tell a rejection from a failure | `test_a_throwing_operation_is_recorded_then_rethrown` (recorded *and* rethrown) |
| A zero threshold or a zero success count | permanently open, or permanently half-open | `test_invalid_configuration_is_rejected` (three rejected, one accepted) |

## Drills

**W02 · `enum class`, underlying types, bit flags.** This item is the drill's "scoped enum with a
`to_string`" exercise in place: `BreakerState` is an `enum class` with no conversion to `int`, `to_string`
is a `constexpr` exhaustive `switch` returning `std::string_view`, and
`test_the_state_names_are_scoped_enums` pins the three names. Write out by hand why `enum class` matters
here: with an unscoped `enum Open` in scope, `if (breaker.state() == Open)` compiles against any integer,
and the compiler stops being able to tell a state from a count.

**D08 · Pattern re-derivation (Observer, Strategy, CRTP).** The breaker is the drill's "which of the 17
patterns would you refuse to implement at work" question answered with code: the GoF State pattern would
make each state a class with virtual `allow()`/`record_*()`, which is the right shape only if the state
carries per-state data and the transition table may stay implicit. Here the transition table is what must
stay visible, so the enum wins. Exercise: rewrite this as `State` subclasses in a scratch file, count the
files and the indirections, then decide which version you would review — and re-derive the breaker from a
blank page in 20 minutes without looking at this one.

## Provenance

No seed snippet of code: the manifest reserves `refreshers/26_design_patterns.cpp` as the row's source, and
that is exactly what it is here — the chapter that dumps 17 GoF patterns, of which the State pattern is the
one this item rejects. The code is written for the ladder: the lazy timeout, the single-trial flag, the
consecutive-failure counter, the recovery threshold, and the `call()` wrapper. The injected clock follows
items 028, 033 and 034 so that every timing assertion is exact rather than "about a second".

Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).
