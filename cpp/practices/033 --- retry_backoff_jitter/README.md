# 033 · Retry with backoff and jitter

Attempts bounded, failures classified, delays exponential and capped, jitter injected, cancellation
honoured, and a total budget that refuses a delay it cannot afford. The loop is twelve lines; the six
decisions around it are the item.

## Problem

- `retry(op, policy, hooks, stop)` calls `op` until it returns a value, the attempt count runs out, the
  caller cancels, or the next delay does not fit the total budget.
- `op` reports failure as `std::expected<T, AttemptFailure>`, and `AttemptFailure::kind` says whether
  another attempt could help. A `Permanent` failure returns on the **first** attempt.
- `RetryPolicy` holds the bounds: `max_attempts`, `base`, `cap`, `factor`, `jitter_ratio`, and an
  optional `budget` for the whole call. A policy that cannot be satisfied is rejected before the first
  attempt, not discovered on attempt four thousand.
- `RetryHooks` injects the two things a test must control: the sleep and the source of the jitter. Both
  have deterministic defaults, because an artefact with a wall clock in it is not reproducible.
- The delay before attempt `n + 1` is `min(cap, base * factor^(n-1))`, dilated into a band of
  `± jitter_ratio` of itself, and never negative, never above `cap`, never a cast of infinity.
- Cancellation via `std::stop_token`: a cancelled call stops **before** the next attempt and before the
  next delay, and the report says `cancelled`.

## Interface

```cpp
enum class FailureKind { Transient, Permanent };

struct AttemptFailure {
    FailureKind kind = FailureKind::Transient;
    int code = 0;
    std::string_view what;
    [[nodiscard]] bool retryable() const noexcept;
};

struct RetryPolicy {
    std::size_t max_attempts = 5;
    std::chrono::milliseconds base{10};      // the delay after the first failure
    std::chrono::milliseconds cap{500};      // the ceiling, and the only thing growth saturates at
    double factor = 2.0;                     // >= 1.0, or it is not backoff
    double jitter_ratio = 0.5;               // the band is [d*(1-r), d*(1+r)), clamped to [0, cap]
    std::optional<std::chrono::milliseconds> budget{};   // nullopt = no total cap
    void validate() const;                   // throws std::invalid_argument; called by retry()
};

struct RetryHooks {
    std::function<void(std::chrono::milliseconds)> sleep;   // default: std::this_thread::sleep_for
    std::function<double()> jitter_unit;                    // default: seeded SplitMix64 in [0, 1)
};

struct RetryReport {
    AttemptFailure last{};
    std::size_t attempts = 0;
    bool cancelled = false;
    bool budget_exhausted = false;
};

[[nodiscard]] std::chrono::milliseconds backoff_delay(const RetryPolicy&, std::size_t attempt,
                                                     double unit) noexcept;

template <class Op>
[[nodiscard]] auto retry(Op&& op, const RetryPolicy& policy, const RetryHooks& hooks,
                         std::stop_token stop = {})
    -> std::expected<typename std::invoke_result_t<Op&>::value_type, RetryReport>;
```

## Why this design

1. **The four failure exits are all data, not exceptions.** Success returns the value; every other
   outcome returns a `RetryReport` that distinguishes "ran out of attempts" from "cancelled" from
   "would have overspent the budget". A caller that cannot tell those apart cannot log them apart, and
   the log is the only thing left at 3 a.m.
2. **Classification lives in the operation.** `FailureKind` is set by the code that saw the error,
   because only it knows whether 503 and 429 are worth a retry and 401 is not. The loop asks
   `retryable()` and obeys; it has no table of status codes, and therefore no table to fall behind the
   server's.
3. **Saturation happens in `double`, before the cast.** `raw *= factor` may pass `cap`, and a wild
   `factor` may reach infinity; the guard `if (!(raw <= cap)) raw = cap;` catches both plus NaN.
   Casting infinity to a rep is undefined behaviour, so a policy bug would otherwise be a crash under
   UBSan and a nonsense delay without it.
4. **Jitter is injected, not seeded internally.** A test that cannot choose the unit value can only
   assert "roughly between", which is not an assertion. With `jitter_unit` injected, unit `0.0` pins the
   lower edge (`d*(1-r)`) and `0.999` pins the upper one, and the default is still deterministic
   (SplitMix64 from a constant seed) so the demo repeats.
5. **The band is clamped, not trusted.** `unit` outside `[0, 1]` is clamped rather than rejected: a
   misbehaving injector must not be able to produce a negative delay or one above `cap`. The policy's
   `jitter_ratio` *is* validated, because that one is configuration.
6. **`cap` bounds the delay; `budget` bounds the whole call.** They answer different questions, and a
   loop with only the first can still exceed a request deadline by `max_attempts * cap`. The budget
   check happens before the sleep, so nothing is paid that cannot be afforded.
7. **Cancellation is checked at the top of every attempt.** That is where a stop is free. Checking after
   the sleep means shutdown waits out the full delay for each in-flight request — the exact milliseconds
   a shutdown path does not have.
8. **`Op&&` with one `std::invoke(op)` per attempt.** A lambda holding a `std::unique_ptr` is
   move-only; taking the callable by value would not compile, and `std::move`-ing it per attempt would
   destroy it on the first retry. Binding it once as an lvalue and invoking it repeatedly is what makes
   "retry a stateful callable" work at all.
9. **The policy is validated eagerly.** `max_attempts == 0`, a negative base, `cap < base`, `factor < 1`
   and a ratio outside `[0, 1]` are all `std::invalid_argument` before the first call. A retry loop is
   the wrong place to discover that the configuration made every delay zero.

## Complexity

| operation | cost |
|---|---|
| one attempt | the operation's own cost, nothing added |
| one delay | O(1) arithmetic in `double`; the exponent is a loop of at most `attempt` steps, each clamped at `cap` |
| the whole call | O(attempts) attempts, O(attempts) delays, O(1) extra space |
| memory | two `std::function`s, one policy, one report — no allocation in the loop itself |

`std::this_thread::sleep_for` is the only blocking call, and it sits behind the injected hook, so the
whole artefact runs in microseconds. On a real client the wall-clock cost is the sum of the delays,
which is why `budget` exists.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Retrying a permanent failure | 401 becomes 401 after 700 ms of backoff, and the caller waits for it | `test_permanent_failure_is_not_retried` (one attempt out of nine allowed) |
| Unbounded exponential growth | `base * factor^n` reaches infinity, the cast is UB, UBSan aborts | `test_hostile_factor_saturates_and_jitter_stays_inside_the_band` (`factor = 1e300`) |
| Jitter applied outside the cap | a "500 ms" ceiling that sleeps 1500 ms | same test: unit `0.999` cannot exceed `cap` |
| Negative jitter | a delay below zero, which `sleep_for` turns into "no wait" while the schedule claims otherwise | same test: unit `0.0` floors at zero |
| A sleep after the last attempt | one delay's worth of latency for an attempt that never happens | `test_attempt_budget_is_exhausted_then_reported` (3 delays for 4 attempts) |
| Checking cancellation after the sleep | shutdown blocks for one more `cap` per in-flight call | `test_cancellation_ends_the_loop_before_the_next_attempt` (the stop is requested *inside* the first sleep, and attempt 2 never runs) |
| Ignoring the total budget | five attempts of 500 ms inside a 100 ms request deadline | `test_total_budget_refuses_a_delay_it_cannot_afford` (20 ms refused after 10 ms was paid) |
| A policy that cannot be satisfied | every delay is zero, so the loop becomes a busy retry | `test_invalid_policy_is_rejected_before_the_first_attempt` (four rejected policies, zero calls made) |

## Drills

**D02 · Perfect forwarding factory.** This item applies the drill's lesson at the one place where it
changes behaviour rather than style: `retry` takes `Op&&` and must *not* copy or re-move the callable,
because the loop invokes it many times. Exercise: change the parameter to `Op op` and confirm the
move-only lambda in `test_move_only_callable_is_invoked_without_being_copied` stops compiling; then
change `std::invoke(op)` to `std::invoke(std::move(op))` and confirm the stateful callable is destroyed
after the first attempt. Both breaks are compile-time or single-attempt failures, which is what you want
from a forwarding bug.

Also worth writing out by hand: the delay table for `base = 100 ms`, `factor = 2`, `cap = 1000 ms` --
`100, 200, 400, 800, 1000, 1000` -- and then the same table with `jitter_ratio = 0.5`, where every value
becomes a band rather than a point.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row, and the drill it
points at (`D02`) is about forwarding rather than about retry loops. Written for the ladder: the
policy/hooks split, the saturating delay, the injected jitter band, the separate total budget, and the
ten tests. The `std::stop_token` integration is C++20; `std::expected` and `std::unexpected` are C++23.

Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).
