/// @file
/// A token bucket: the rate limiter you can explain in one sentence ("tokens accrue at a fixed rate up
/// to a ceiling, and a request costs tokens"), and the five ways a hand-written one gets it wrong.
///
/// * **Time is injected, not read.** `TokenBucket` takes a `Now` callable. A limiter that calls
///   `steady_clock::now()` internally can only be tested by sleeping, which makes the test slow and the
///   assertion vague ("about one token arrived"). With the clock injected, "100 ms later" is one line
///   and the expectation is exact.
/// * **Refill is computed from elapsed time, never incremented per call.** `tokens += rate * 0.001` on
///   every request makes the rate depend on how often the caller asks -- a busy client refills faster
///   than an idle one. `tokens = min(capacity, tokens + elapsed * rate)` depends only on the clock.
/// * **Sub-millisecond precision is the whole point of `std::chrono`.** `duration_cast<milliseconds>`
///   truncates 400 us to 0, so a caller that polls faster than 1 kHz never accrues anything: a bucket
///   configured for 1 token/second starves forever. `duration<double>` keeps the fraction; the polling
///   test is the one that catches the truncation.
/// * **Capacity bounds the burst; the rate bounds the average.** A bucket idle for an hour hands out
///   `capacity` tokens, not `capacity + 3600 * rate`. Clamping *after* the addition is what makes an
///   idle limiter indistinguishable from a busy one at the moment the burst arrives.
/// * **A clock that steps backwards may not remove tokens.** `elapsed <= 0` returns early; a wall clock
///   in a rate limiter is the classic way to mint tokens during an NTP correction.
/// * **Fractional tokens are tokens.** A rate of 0.5/s that truncates to 0 never refills, and one that
///   rounds up refills at double speed. `tokens_` is a `double` and a request is `>= n`, not `> n - 1`.
/// * **Check-and-take must be one locked operation.** Reading `available()` and then taking is a
///   time-of-check/time-of-use bug: with three tokens left and eight threads, a split API hands out more
///   than three. `SharedTokenBucket` locks around the arithmetic, and the thread test pins the invariant
///   (`capacity` successes, never more) without depending on the interleaving.
/// * **An impossible limiter is rejected at construction.** A zero or NaN capacity, a negative rate, or
///   `initial > capacity` throws `std::invalid_argument`. The alternative -- silently clamping -- hides a
///   configuration error until the first request is refused for no visible reason.

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <functional>
#include <limits>
#include <mutex>
#include <stdexcept>
#include <string_view>
#include <thread>
#include <utility>
#include <vector>

namespace ladder {

class TokenBucket {
public:
    using Clock = std::chrono::steady_clock;
    using TimePoint = Clock::time_point;
    /// The clock is a dependency, not a call inside the class. `steady_clock::now` is the production
    /// default; a test passes a lambda over a variable it controls.
    using Now = std::function<TimePoint()>;

    /// Starts full: a fresh limiter is allowed its whole burst.
    TokenBucket(double capacity, double refill_per_second, Now now)
        : TokenBucket(capacity, refill_per_second, std::move(now), capacity) {}

    TokenBucket(double capacity, double refill_per_second, Now now, double initial_tokens)
        : capacity_(capacity), refill_per_second_(refill_per_second), now_(std::move(now)) {
        // `!(x > 0)` rather than `x <= 0` so that NaN is rejected too.
        if (!(capacity > 0.0)) throw std::invalid_argument("capacity must be positive");
        if (!(refill_per_second >= 0.0)) {
            throw std::invalid_argument("refill rate must not be negative");
        }
        if (!(initial_tokens >= 0.0)) {
            throw std::invalid_argument("initial tokens must not be negative");
        }
        if (!(initial_tokens <= capacity)) {
            throw std::invalid_argument("initial tokens must not exceed the capacity");
        }
        if (!now_) throw std::invalid_argument("the bucket needs a clock");
        tokens_ = initial_tokens;
        last_ = now_();
    }

    /// Refills, then takes `n` tokens if there are that many. All-or-nothing: a refused request leaves
    /// the bucket untouched.
    [[nodiscard]] bool try_acquire(double n = 1.0) {
        if (!(n > 0.0)) throw std::invalid_argument("a request must ask for a positive number of tokens");
        refill();
        if (tokens_ < n) return false;
        tokens_ -= n;
        return true;
    }

    /// The tokens available *now*, refilled to the current instant. Reporting without refilling is the
    /// classic "the bucket looks empty but a request would have succeeded" bug.
    [[nodiscard]] double available() {
        refill();
        return tokens_;
    }

    [[nodiscard]] double capacity() const noexcept { return capacity_; }
    [[nodiscard]] double refill_rate() const noexcept { return refill_per_second_; }

private:
    void refill() {
        const TimePoint now = now_();
        const std::chrono::nanoseconds elapsed = now - last_;
        last_ = now;
        if (elapsed <= std::chrono::nanoseconds::zero()) return;  // a backwards clock adds nothing
        const double seconds = std::chrono::duration<double>(elapsed).count();
        tokens_ = std::min(capacity_, tokens_ + seconds * refill_per_second_);
    }

    double capacity_;
    double refill_per_second_;
    Now now_;
    double tokens_ = 0.0;
    TimePoint last_{};
};

/// The same arithmetic behind a mutex. The lock is the entire difference: `try_acquire` reads *and*
/// writes `tokens_`, so an unlocked bucket shared between threads loses updates and hands out more than
/// its capacity.
class SharedTokenBucket {
public:
    SharedTokenBucket(double capacity, double refill_per_second, TokenBucket::Now now)
        : bucket_(capacity, refill_per_second, std::move(now)) {}

    [[nodiscard]] bool try_acquire(double n = 1.0) {
        const std::lock_guard<std::mutex> lock(mutex_);
        return bucket_.try_acquire(n);
    }

    [[nodiscard]] double available() {
        const std::lock_guard<std::mutex> lock(mutex_);
        return bucket_.available();
    }

    [[nodiscard]] double capacity() const noexcept { return bucket_.capacity(); }

private:
    std::mutex mutex_;
    TokenBucket bucket_;
};

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::SharedTokenBucket;
using ladder::TokenBucket;

using Milliseconds = std::chrono::milliseconds;
using Microseconds = std::chrono::microseconds;
using Nanoseconds = std::chrono::nanoseconds;
using Seconds = std::chrono::seconds;

int failures = 0;

void check(bool ok, std::string_view what) {
    if (!ok) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

template <class A, class B>
void check_eq(const A& actual, const B& expected, std::string_view what) {
    if (!(actual == expected)) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

/// Tokens are `double`s, so an assertion about an accrued amount needs a tolerance; 1e-9 of a token is
/// far below anything a rate limiter decides on and far above `double`'s own rounding here.
void check_near(double actual, double expected, std::string_view what) {
    if (!(std::abs(actual - expected) <= 1e-9)) {
        std::fprintf(stderr, "FAIL: %.*s (%.12f vs %.12f)\n", static_cast<int>(what.size()), what.data(),
                     actual, expected);
        ++failures;
    }
}

/// The clock the tests own. Nothing sleeps, so every expectation below is exact rather than "about".
struct ManualClock {
    TokenBucket::TimePoint epoch{};

    [[nodiscard]] TokenBucket::Now now() {
        return [this] { return epoch; };
    }
    void advance(Nanoseconds delta) { epoch += delta; }
};

void test_the_burst_is_handed_out_then_refused() {
    ManualClock clock;
    TokenBucket bucket(2.0, 1.0, clock.now());  // capacity 2, one token per second, starts full

    check_near(bucket.available(), 2.0, "a fresh bucket starts with its whole burst");
    check(bucket.try_acquire(), "the first request is granted");
    check(bucket.try_acquire(), "the second request is granted");
    check(!bucket.try_acquire(), "the third is refused while the clock has not moved");
    check_near(bucket.available(), 0.0, "and a refused request took nothing");
}

void test_refill_follows_elapsed_time() {
    ManualClock clock;
    // Eight tokens per second, so 125 ms is exactly one token in binary floating point and the
    // assertions below are exact rather than "close enough".
    TokenBucket bucket(5.0, 8.0, clock.now(), 0.0);

    check(!bucket.try_acquire(), "an empty bucket refuses");
    clock.advance(Microseconds{62500});
    check(!bucket.try_acquire(), "62.5 ms is half a token, which is not a token");
    clock.advance(Microseconds{62500});
    check(bucket.try_acquire(), "125 ms at eight per second is exactly one token");
    check_near(bucket.available(), 0.0, "and it was spent");
}

void test_capacity_caps_an_idle_refill() {
    ManualClock clock;
    TokenBucket bucket(5.0, 100.0, clock.now(), 0.0);

    clock.advance(Seconds{3600});
    check_near(bucket.available(), 5.0,
               "an hour of idleness is a burst of `capacity`, not 360000 tokens");
    check(bucket.try_acquire(5.0), "the whole burst is spendable");
    check(!bucket.try_acquire(), "and no more than the burst");
}

void test_polling_faster_than_a_millisecond_still_accrues() {
    ManualClock clock;
    TokenBucket bucket(10.0, 1.0, clock.now(), 0.0);  // one token per second

    // 2500 polls, 400 us apart: one second in total. A `duration_cast<milliseconds>` implementation
    // truncates every step to 0 ms and accrues nothing, which is the starvation this pins.
    for (int i = 0; i < 2500; ++i) {
        clock.advance(Microseconds{400});
        (void)bucket.available();
    }

    check_near(bucket.available(), 1.0, "2500 polls of 400 us accrue the same second as one poll");
    // The sum of 2500 `double`s lands a hair under 1.0, and `try_acquire` compares strictly -- it does
    // not carry an epsilon. One extra microsecond of clock is cheaper than a fudge factor in the
    // limiter, and it keeps the production comparison honest.
    clock.advance(Microseconds{1});
    check(bucket.try_acquire(), "and the accrued token can be spent");
}

void test_a_request_larger_than_capacity_never_succeeds() {
    ManualClock clock;
    TokenBucket bucket(5.0, 1000.0, clock.now(), 0.0);

    clock.advance(Seconds{10});  // 10 000 tokens' worth of time
    check(!bucket.try_acquire(6.0), "a request above the capacity can never be satisfied");
    check_near(bucket.available(), 5.0, "and it must not consume what the bucket holds");
    check(bucket.try_acquire(5.0), "the entire burst is still available");
}
void test_a_backwards_clock_never_removes_tokens() {
    ManualClock clock;
    TokenBucket bucket(5.0, 10.0, clock.now());  // starts full

    check(bucket.try_acquire(3.0), "three of the five tokens are spent");
    clock.advance(Nanoseconds{-500000000});  // the clock steps back half a second
    check_near(bucket.available(), 2.0, "a backwards clock neither adds nor removes tokens");
    check(bucket.try_acquire(2.0), "and the two remaining tokens are still there");
}

void test_fractional_tokens_accumulate() {
    ManualClock clock;
    TokenBucket bucket(1.0, 0.5, clock.now(), 0.0);  // half a token per second

    clock.advance(Seconds{1});
    check_near(bucket.available(), 0.5, "one second at half a token per second is half a token");
    check(!bucket.try_acquire(), "which is not enough for a whole request");
    check(bucket.try_acquire(0.5), "but it is enough for a request of half a token");
    check_near(bucket.available(), 0.0, "and that empties the bucket");

    clock.advance(Seconds{1});
    check(bucket.try_acquire(0.5), "the next second accrues the same half token");
}

void test_invalid_configuration_is_rejected() {
    ManualClock clock;
    const auto rejects = [&clock](double capacity, double rate, double initial) {
        try {
            (void)TokenBucket(capacity, rate, clock.now(), initial);
        } catch (const std::invalid_argument&) {
            return true;
        }
        return false;
    };

    check(rejects(0.0, 1.0, 0.0), "a zero capacity can never hold a token");
    check(rejects(-1.0, 1.0, 0.0), "a negative capacity is not a bucket");
    check(rejects(std::numeric_limits<double>::quiet_NaN(), 1.0, 0.0), "NaN capacity is an error");
    check(rejects(1.0, -1.0, 0.0), "a negative refill rate would drain the bucket on its own");
    check(rejects(1.0, 1.0, 2.0), "more initial tokens than capacity is a contradiction");
    check(rejects(1.0, 1.0, -1.0), "negative initial tokens are rejected too");
    check(!rejects(1.0, 0.0, 1.0), "a zero rate is a burst-only limiter, not an error");
    check(!rejects(1.0, 1.0, 1.0), "and an ordinary bucket is accepted");

    TokenBucket bucket(1.0, 1.0, clock.now());
    bool threw = false;
    try {
        (void)bucket.try_acquire(0.0);
    } catch (const std::invalid_argument&) {
        threw = true;
    }
    check(threw, "a request for zero tokens is a bug in the caller, not a free request");
}

void test_shared_bucket_never_hands_out_more_than_capacity() {
    ManualClock clock;  // frozen, so there is no refill to reason about
    SharedTokenBucket bucket(3.0, 1.0, clock.now());

    std::atomic<int> granted{0};
    std::vector<std::thread> threads;
    threads.reserve(8);
    for (int i = 0; i < 8; ++i) {
        threads.emplace_back([&bucket, &granted] {
            if (bucket.try_acquire()) granted.fetch_add(1, std::memory_order_relaxed);
        });
    }
    for (std::thread& thread : threads) thread.join();

    check_eq(granted.load(), 3, "eight threads and three tokens: exactly three requests succeed");
    check_near(bucket.available(), 0.0, "and the bucket is empty afterwards");
}

int run_tests() {
    test_the_burst_is_handed_out_then_refused();
    test_refill_follows_elapsed_time();
    test_capacity_caps_an_idle_refill();
    test_polling_faster_than_a_millisecond_still_accrues();
    test_a_request_larger_than_capacity_never_succeeds();
    test_a_backwards_clock_never_removes_tokens();
    test_fractional_tokens_accumulate();
    test_invalid_configuration_is_rejected();
    test_shared_bucket_never_hands_out_more_than_capacity();
    return failures == 0 ? 0 : 1;
}

/// The demo is a timeline: capacity 3, two tokens per second, a request every 100 ms. It shows the
/// burst at the start and the steady state where most of the later requests are refused.
void demo() {
    ManualClock clock;
    TokenBucket bucket(3.0, 2.0, clock.now());  // starts full, so the burst is visible

    std::printf("-- capacity 3, refill 2 tokens/s, a request every 100 ms --\n");
    std::printf("  %-10s %-6s %s\n", "t (ms)", "verdict", "tokens after");
    int granted = 0;
    for (int i = 0; i <= 20; ++i) {
        const bool ok = bucket.try_acquire();
        if (ok) ++granted;
        const auto ms = std::chrono::duration_cast<Milliseconds>(clock.epoch.time_since_epoch());
        std::printf("  %-10lld %-6s %.2f\n", static_cast<long long>(ms.count()), ok ? "allow" : "deny",
                    bucket.available());
        clock.advance(Milliseconds{100});
    }
    std::printf("  granted %d of 21 requests (2 tokens/s over 2 s is 4, plus the burst of 3)\n", granted);

    std::printf("\n-- and a bucket left idle --\n");
    ManualClock idle;
    TokenBucket sleeping(5.0, 100.0, idle.now(), 0.0);
    idle.advance(Seconds{1});
    std::printf("  after 1 s  at 100/s: %.1f tokens (capped at 5)\n", sleeping.available());
    idle.advance(Seconds{3600});
    std::printf("  after 1 h  at 100/s: %.1f tokens (still capped at 5)\n", sleeping.available());
}

}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run_tests();
    if (selftest) {
        std::printf("%s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
        return status;
    }
    demo();
    return status;
}

