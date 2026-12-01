# 034 · Token bucket rate limiter

Tokens accrue at a fixed rate up to a capacity; a request costs tokens or is refused. The arithmetic is
four lines, and the reason this is an item is that the four lines are where the precision, the burst
bound and the thread safety all live at once.

## Problem

- `try_acquire(n)` refills from elapsed time, then takes `n` tokens if the bucket holds that many. It is
  all-or-nothing: a refused request changes nothing.
- `available()` reports the tokens at *now*, refilled — a report that skips the refill says "empty" about
  a bucket a request would have succeeded against.
- The clock is injected. A limiter that reads `steady_clock::now()` inside itself can only be tested by
  sleeping, so the expectation becomes "roughly one token"; here "125 ms later" is one line and the
  answer is exact.
- `capacity` bounds the burst, the rate bounds the average. A bucket idle for an hour hands out
  `capacity` tokens, not `capacity + 3600 * rate`.
- An impossible configuration (zero/NaN capacity, negative rate, `initial > capacity`, a null clock)
  throws `std::invalid_argument` at construction; a request for zero or a negative number of tokens
  throws at the call.
- `SharedTokenBucket` is the same arithmetic behind a `std::mutex`, because `try_acquire` both reads and
  writes the token count.

## Interface

```cpp
class TokenBucket {
public:
    using TimePoint = std::chrono::steady_clock::time_point;
    using Now = std::function<TimePoint()>;              // injected: no clock call inside the class

    TokenBucket(double capacity, double refill_per_second, Now now);            // starts full
    TokenBucket(double capacity, double refill_per_second, Now now, double initial_tokens);

    [[nodiscard]] bool try_acquire(double n = 1.0);      // refill, then take or refuse
    [[nodiscard]] double available();                    // refill, then report
    [[nodiscard]] double capacity() const noexcept;
    [[nodiscard]] double refill_rate() const noexcept;
};

class SharedTokenBucket {
public:
    SharedTokenBucket(double capacity, double refill_per_second, TokenBucket::Now now);
    [[nodiscard]] bool try_acquire(double n = 1.0);      // one lock around check-and-take
    [[nodiscard]] double available();
    [[nodiscard]] double capacity() const noexcept;
};
```

## Why this design

1. **Refill is a function of elapsed time, not of call count.** `tokens = min(capacity, tokens + seconds
   * rate)` means ten requests in one millisecond and one request after a minute agree about how many
   tokens exist. A per-call increment (`tokens += rate / calls_per_second`) cannot, because the code does
   not know `calls_per_second` — and that is exactly the bug it hides.
2. **`duration<double>` instead of `duration_cast<milliseconds>`.** The cast truncates; at a 400 µs
   polling interval every sample becomes 0 ms and the bucket never refills. Item 028 makes the same point
   about `wait_until` versus `wait_for`; here the casualty is throughput rather than latency.
3. **The clamp happens after the addition, every time.** `std::min(capacity_, …)` is what makes an idle
   limiter worth exactly its burst. An implementation that adds first and clamps only when it remembers
   to is an implementation whose burst depends on how long the process was idle.
4. **`last_` advances on every call, including the ones that add nothing.** Otherwise the elapsed time
   since the last *refill* (rather than the last *call*) accumulates and the next request sees a windfall
   — the "banked idle time" bug. Advancing first and returning early for a non-positive interval is the
   smallest correct form.
5. **A backwards clock is clamped, not trusted.** `elapsed <= 0` returns before touching `tokens_`.
   `std::chrono::steady_clock` cannot go backwards, which is why it is the default — but the injected
   clock can, and a wall-clock variant definitely will.
6. **Tokens are `double`s and the comparison is strict.** Fractional rates are real (0.5/s is a valid
   quota), so integer tokens would round a slow limiter to zero. The consequence is stated rather than
   hidden: `available() == 1.0 - 1e-16` refuses a request for one token, and the polling test gives the
   clock a microsecond of margin instead of giving the production code an epsilon.
7. **The lock goes around the arithmetic, not around a snapshot.** An API split into `available()` and
   `take()` is a time-of-check/time-of-use bug: two threads both read one token and both take it. There is
   no read-only path in `SharedTokenBucket` that a caller could combine into a race, because `available()`
   takes the same lock.
8. **Configuration errors throw; rate decisions do not.** A refused request is `false`, not an exception —
   refusal is the normal case for a limiter. A capacity of zero is not a normal case, it is a deployment
   that will refuse everything, so it fails at construction, where the stack trace still names the
   configuration.

## Complexity

| operation | cost |
|---|---|
| `try_acquire` | O(1): one timestamp difference, one multiply, one compare, one subtract |
| `available` | O(1), same refill |
| `SharedTokenBucket::try_acquire` | O(1) plus one uncontended `std::mutex` acquire/release |
| memory | five scalars and one `std::function`; no allocation per request |
| clock reads | exactly one per call, which is what makes the injected-clock tests exact |

The mutex is the whole concurrency story here, and it is enough because the critical section is four
instructions long. At millions of requests per second the contention, not the arithmetic, would be the
cost — striping the bucket per shard, or a CAS on the token count, is the next step, and neither belongs
in the version that has to stay readable.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `duration_cast<milliseconds>` in the refill | sub-millisecond pollers never accrue; a 1 token/s bucket starves forever | `test_polling_faster_than_a_millisecond_still_accrues` (2500 polls of 400 µs = 1 token) |
| Incrementing tokens per call | the effective rate follows the caller's polling frequency | `test_refill_follows_elapsed_time` (62.5 ms is half a token, 125 ms is one) |
| Clamping before adding, or not at all | an hour of idleness pays out 360 000 tokens | `test_capacity_caps_an_idle_refill` (still 5 after 3600 s at 100/s) |
| Requesting more than `capacity` | a request that can never succeed still drains the bucket | `test_a_request_larger_than_capacity_never_succeeds` (5 tokens kept after a refused 6) |
| Trusting the clock | a backwards step removes tokens, or mints them, depending on the sign bug | `test_a_backwards_clock_never_removes_tokens` (`-500 ms` changes nothing) |
| Integer tokens | a 0.5/s limiter refills 0 tokens forever, or 1 per second (double the quota) | `test_fractional_tokens_accumulate` |
| Check-then-take without one lock | eight threads take three tokens and four succeed | `test_shared_bucket_never_hands_out_more_than_capacity` (8 threads, frozen clock, exactly 3) |
| Accepting a zero capacity or a NaN | every request refused, or comparisons that are always false | `test_invalid_configuration_is_rejected` (six rejected configurations) |

## Drills

[`X08`](../../README.md#x08--concurrency-hardening) (timed, synchronised state under
TSan) in [§5](../../README.md#5-theory-drills), plus the three exercises the tests here
already encode — read them as the drill:

- Replace the refill with `duration_cast<milliseconds>` and run the polling test: it fails, which is the
  point. Then restore `duration<double>`.
- Delete the `elapsed <= 0` guard and reverse the clock in
  `test_a_backwards_clock_never_removes_tokens`: `available()` goes *up* after a step backwards.
- Replace `SharedTokenBucket`'s lock with plain member access and run the eight-thread test under
  `-fsanitize=thread`; then put the lock back and confirm TSan is quiet again.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. Written for the
ladder — the injected clock, the `duration<double>` refill, the burst bound, the strict comparison and
its stated consequence, and the locked variant with its eight-thread test. The rate-limiter shape itself
is standard; what is specific here is that each of those decisions has a test that fails when it is
undone.

Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).
