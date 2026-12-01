/// @file
/// A circuit breaker: three states, two thresholds, one timer, and the reason the naive version either
/// never opens or never recovers.
///
/// * **Three states, one `enum class`.** `Closed` passes calls through, `Open` rejects them without
///   calling anything, `HalfOpen` admits a single trial. An `enum class` with a `switch` is exhaustive
///   here, and the transition table *is* the design -- a class hierarchy per state (the GoF "State"
///   pattern) buys the ability to add a fourth state, which would itself be a redesign of the transition
///   table. `W02` is the drill: scoped enums, `std::string_view to_string`, no implicit conversion to
///   `int` at a call site.
/// * **Consecutive failures, not total failures.** A breaker that counts every failure since process
///   start opens eventually whatever happens. The counter resets on the first success, so "three in a
///   row" means what it says.
/// * **`Open` is a timer, and the transition out of it is lazy.** No thread, no timer callback: `allow()`
///   compares the injected clock against `opened_at_ + reset_timeout` and moves to `HalfOpen` when the
///   window has passed. A background thread would add a lifetime to manage and would still have to handle
///   "no traffic", which a lazy check handles for free.
/// * **Half-open admits one trial at a time.** Without a `trial_in_flight_` flag, every queued caller is
///   admitted at the instant the window closes, which is the thundering herd the breaker exists to
///   prevent -- and it reports "recovered" on the strength of one lucky response.
/// * **One success is not recovery; the threshold says how many.** `half_open_successes` defaults to 1
///   but is configurable, because closing on a single trial is how a flapping dependency keeps a breaker
///   oscillating.
/// * **A failure in `HalfOpen` re-opens and restarts the clock.** Re-opening without resetting
///   `opened_at_` means the next trial is admitted immediately, which turns the breaker into a retry loop
///   with extra steps.
/// * **`call()` records the outcome for you.** Forgetting `record_failure()` on one error path is the
///   defect this design removes: the wrapper records `false` and exceptions, rethrows after recording, and
///   returns `false` *without calling the operation* when the breaker is open.
/// * **The class is not thread-safe, and says so.** `allow()` and the matching `record_*()` must be one
///   critical section, which is why a shared breaker needs a wrapper like the one in `034` rather than a
///   lock inside every method -- `allow()` and `record()` are two calls, and a lock per call would still
///   let a caller forget the second one.

#include <chrono>
#include <cstdio>
#include <functional>
#include <stdexcept>
#include <string_view>
#include <utility>

namespace ladder {

enum class BreakerState { Closed, Open, HalfOpen };

[[nodiscard]] constexpr std::string_view to_string(BreakerState state) noexcept {
    switch (state) {
        case BreakerState::Closed:
            return "closed";
        case BreakerState::Open:
            return "open";
        case BreakerState::HalfOpen:
            return "half-open";
    }
    return "unknown";
}

struct BreakerConfig {
    std::size_t failure_threshold = 3;    // consecutive failures that open the breaker
    std::size_t half_open_successes = 1;  // consecutive successes that close it again
    std::chrono::milliseconds reset_timeout{1000};

    void validate() const {
        if (failure_threshold == 0) throw std::invalid_argument("failure_threshold must be at least 1");
        if (half_open_successes == 0) {
            throw std::invalid_argument("half_open_successes must be at least 1");
        }
        if (reset_timeout.count() < 0) throw std::invalid_argument("reset_timeout must not be negative");
    }
};

class CircuitBreaker {
public:
    using Clock = std::chrono::steady_clock;
    using TimePoint = Clock::time_point;
    using Now = std::function<TimePoint()>;

    CircuitBreaker(BreakerConfig config, Now now)
        : config_(config), now_(std::move(now)), opened_at_(now_()) {
        config_.validate();
    }

    /// "May this call proceed?" -- and the only place the Open -> HalfOpen transition happens.
    [[nodiscard]] bool allow() {
        switch (state_) {
            case BreakerState::Closed:
                return true;
            case BreakerState::Open:
                if (now_() - opened_at_ < config_.reset_timeout) return false;
                state_ = BreakerState::HalfOpen;
                half_open_successes_ = 0;
                trial_in_flight_ = true;  // this caller is the trial
                return true;
            case BreakerState::HalfOpen:
                if (trial_in_flight_) return false;  // one probe at a time, never a herd
                trial_in_flight_ = true;
                return true;
        }
        return false;
    }

    void record_success() {
        switch (state_) {
            case BreakerState::Closed:
                consecutive_failures_ = 0;
                return;
            case BreakerState::HalfOpen:
                trial_in_flight_ = false;
                ++half_open_successes_;
                if (half_open_successes_ >= config_.half_open_successes) close();
                return;
            case BreakerState::Open:
                return;  // nothing was in flight; a success cannot happen in this state
        }
    }

    void record_failure() {
        switch (state_) {
            case BreakerState::Closed:
                ++consecutive_failures_;
                if (consecutive_failures_ >= config_.failure_threshold) open();
                return;
            case BreakerState::HalfOpen:
                open();  // the trial failed: re-open *and* restart the timer
                return;
            case BreakerState::Open:
                return;
        }
    }

    /// Runs `operation` if it is allowed, records the outcome, and rethrows after recording. A rejected
    /// call returns `false` without invoking the operation at all -- that is the point of the breaker.
    [[nodiscard]] bool call(const std::function<bool()>& operation) {
        if (!allow()) {
            ++rejected_;
            return false;
        }
        bool ok = false;
        try {
            ok = operation();
        } catch (...) {
            record_failure();
            throw;  // recorded, then propagated: swallowing would hide the dependency's error
        }
        if (ok) {
            record_success();
        } else {
            record_failure();
        }
        return ok;
    }

    [[nodiscard]] BreakerState state() const noexcept { return state_; }
    [[nodiscard]] std::size_t consecutive_failures() const noexcept { return consecutive_failures_; }
    [[nodiscard]] std::size_t opens() const noexcept { return opens_; }
    [[nodiscard]] std::size_t rejected() const noexcept { return rejected_; }
    [[nodiscard]] const BreakerConfig& config() const noexcept { return config_; }

private:
    void open() {
        state_ = BreakerState::Open;
        opened_at_ = now_();  // the timer restarts, whether we came from Closed or from HalfOpen
        consecutive_failures_ = config_.failure_threshold;
        half_open_successes_ = 0;
        trial_in_flight_ = false;
        ++opens_;
    }

    void close() {
        state_ = BreakerState::Closed;
        consecutive_failures_ = 0;
        half_open_successes_ = 0;
        trial_in_flight_ = false;
    }

    BreakerConfig config_;
    Now now_;
    BreakerState state_ = BreakerState::Closed;
    TimePoint opened_at_{};
    std::size_t consecutive_failures_ = 0;
    std::size_t half_open_successes_ = 0;
    std::size_t opens_ = 0;
    std::size_t rejected_ = 0;
    bool trial_in_flight_ = false;
};

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::BreakerConfig;
using ladder::BreakerState;
using ladder::CircuitBreaker;
using ladder::to_string;

using Milliseconds = std::chrono::milliseconds;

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

/// The clock the tests own; nothing sleeps, so "one second later" is one statement.
struct ManualClock {
    CircuitBreaker::TimePoint epoch{};
    [[nodiscard]] CircuitBreaker::Now now() {
        return [this] { return epoch; };
    }
    void advance(Milliseconds delta) { epoch += delta; }
};

BreakerConfig config_of(std::size_t threshold, std::size_t successes, Milliseconds reset) {
    BreakerConfig config;
    config.failure_threshold = threshold;
    config.half_open_successes = successes;
    config.reset_timeout = reset;
    return config;
}

void test_the_state_names_are_scoped_enums() {
    check_eq(to_string(BreakerState::Closed), std::string_view{"closed"}, "closed has a name");
    check_eq(to_string(BreakerState::Open), std::string_view{"open"}, "open has a name");
    check_eq(to_string(BreakerState::HalfOpen), std::string_view{"half-open"}, "half-open has a name");
}

void test_closed_breaker_counts_consecutive_failures() {
    ManualClock clock;
    CircuitBreaker breaker(config_of(3, 1, Milliseconds{1000}), clock.now());

    check_eq(breaker.state(), BreakerState::Closed, "a new breaker is closed");
    check(breaker.allow(), "and admits calls");
    breaker.record_failure();
    breaker.record_failure();
    check_eq(breaker.consecutive_failures(), std::size_t{2}, "two failures are counted");
    check_eq(breaker.state(), BreakerState::Closed, "but two is below the threshold of three");
    check(breaker.allow(), "so calls still pass");
}

void test_threshold_opens_the_breaker() {
    ManualClock clock;
    CircuitBreaker breaker(config_of(3, 1, Milliseconds{1000}), clock.now());

    for (int i = 0; i < 3; ++i) {
        check(breaker.allow(), "the call before the threshold is admitted");
        breaker.record_failure();
    }

    check_eq(breaker.state(), BreakerState::Open, "the third consecutive failure opens it");
    check_eq(breaker.opens(), std::size_t{1}, "and the transition is counted once");
    check(!breaker.allow(), "an open breaker admits nothing");
}

void test_open_breaker_rejects_until_the_reset_timeout() {
    ManualClock clock;
    CircuitBreaker breaker(config_of(1, 1, Milliseconds{1000}), clock.now());

    check(breaker.allow(), "the first call passes");
    breaker.record_failure();
    check_eq(breaker.state(), BreakerState::Open, "one failure against a threshold of one opens it");

    clock.advance(Milliseconds{999});
    check(!breaker.allow(), "999 ms of a 1000 ms window is not enough");
    clock.advance(Milliseconds{1});
    check(breaker.allow(), "the millisecond the window closes, a trial is admitted");
    check_eq(breaker.state(), BreakerState::HalfOpen, "and the state moved to half-open");
}

void test_half_open_admits_one_trial_at_a_time() {
    ManualClock clock;
    CircuitBreaker breaker(config_of(1, 2, Milliseconds{1000}), clock.now());

    check(breaker.allow(), "closed: the call passes");
    breaker.record_failure();
    clock.advance(Milliseconds{1000});

    check(breaker.allow(), "the first caller after the window is the trial");
    check(!breaker.allow(), "every other caller is refused while the trial is in flight");
    check(!breaker.allow(), "however many of them there are");

    breaker.record_success();
    check(breaker.allow(), "once the trial reported, the next one is admitted");
}
void test_success_closes_the_breaker_after_the_configured_trials() {
    ManualClock clock;
    CircuitBreaker breaker(config_of(1, 2, Milliseconds{1000}), clock.now());

    check(breaker.allow(), "closed: the call passes");
    breaker.record_failure();
    clock.advance(Milliseconds{1000});

    check(breaker.allow(), "first trial");
    breaker.record_success();
    check_eq(breaker.state(), BreakerState::HalfOpen, "one success out of two is not recovery");

    check(breaker.allow(), "second trial");
    breaker.record_success();
    check_eq(breaker.state(), BreakerState::Closed, "the second success closes the breaker");
    check_eq(breaker.consecutive_failures(), std::size_t{0}, "and the failure counter is cleared");
    check(breaker.allow(), "traffic flows again");
}

void test_failure_in_half_open_reopens_and_restarts_the_timer() {
    ManualClock clock;
    CircuitBreaker breaker(config_of(1, 1, Milliseconds{1000}), clock.now());

    check(breaker.allow(), "closed: the call passes");
    breaker.record_failure();
    clock.advance(Milliseconds{1000});
    check(breaker.allow(), "the trial is admitted");
    check_eq(breaker.state(), BreakerState::HalfOpen, "and the state is half-open");

    breaker.record_failure();
    check_eq(breaker.state(), BreakerState::Open, "a failed trial re-opens the breaker");
    check_eq(breaker.opens(), std::size_t{2}, "second open, counted");
    check(!breaker.allow(), "and the window starts again, so nothing passes yet");

    clock.advance(Milliseconds{999});
    check(!breaker.allow(), "999 ms after the failed trial is still inside the window");
    clock.advance(Milliseconds{1});
    check(breaker.allow(), "1000 ms after the failed trial, not after the first open");
}

void test_a_success_resets_the_consecutive_counter() {
    ManualClock clock;
    CircuitBreaker breaker(config_of(3, 1, Milliseconds{1000}), clock.now());

    breaker.record_failure();
    breaker.record_failure();
    breaker.record_success();
    check_eq(breaker.consecutive_failures(), std::size_t{0}, "one success clears two failures");

    breaker.record_failure();
    breaker.record_failure();
    check_eq(breaker.state(), BreakerState::Closed, "two more failures are still below the threshold");
    breaker.record_failure();
    check_eq(breaker.state(), BreakerState::Open, "only three *consecutive* failures open it");
}

void test_call_records_outcomes_and_skips_the_operation_when_open() {
    ManualClock clock;
    CircuitBreaker breaker(config_of(2, 1, Milliseconds{1000}), clock.now());

    int calls = 0;
    const auto failing = [&calls] {
        ++calls;
        return false;
    };
    check(!breaker.call(failing), "a failing operation reports failure");
    check(!breaker.call(failing), "the second failure reaches the threshold");
    check_eq(breaker.state(), BreakerState::Open, "and the breaker is open");

    check(!breaker.call(failing), "a call against an open breaker returns false");
    check_eq(calls, 2, "without invoking the operation at all");
    check_eq(breaker.rejected(), std::size_t{1}, "and the rejection is counted");

    clock.advance(Milliseconds{1000});
    check(breaker.call([] { return true; }), "after the window, a successful trial is recorded");
    check_eq(breaker.state(), BreakerState::Closed, "and it closes the breaker");
}

void test_a_throwing_operation_is_recorded_then_rethrown() {
    ManualClock clock;
    CircuitBreaker breaker(config_of(1, 1, Milliseconds{1000}), clock.now());

    bool threw = false;
    try {
        (void)breaker.call([]() -> bool { throw std::runtime_error("backend down"); });
    } catch (const std::runtime_error&) {
        threw = true;
    }
    check(threw, "the exception reaches the caller");
    check_eq(breaker.state(), BreakerState::Open, "but not before it was recorded as a failure");
}

void test_invalid_configuration_is_rejected() {
    ManualClock clock;
    const auto rejects = [&clock](const BreakerConfig& config) {
        try {
            (void)CircuitBreaker(config, clock.now());
        } catch (const std::invalid_argument&) {
            return true;
        }
        return false;
    };

    check(rejects(config_of(0, 1, Milliseconds{1000})), "a zero failure threshold would open immediately");
    check(rejects(config_of(1, 0, Milliseconds{1000})), "a zero success threshold could never close");
    check(rejects(config_of(1, 1, Milliseconds{-1})), "a negative reset timeout is not a window");
    check(!rejects(config_of(1, 1, Milliseconds{0})), "a zero window is legal: retry immediately");
}



int run_tests() {
    test_the_state_names_are_scoped_enums();
    test_closed_breaker_counts_consecutive_failures();
    test_threshold_opens_the_breaker();
    test_open_breaker_rejects_until_the_reset_timeout();
    test_half_open_admits_one_trial_at_a_time();
    test_success_closes_the_breaker_after_the_configured_trials();
    test_failure_in_half_open_reopens_and_restarts_the_timer();
    test_a_success_resets_the_consecutive_counter();
    test_call_records_outcomes_and_skips_the_operation_when_open();
    test_a_throwing_operation_is_recorded_then_rethrown();
    test_invalid_configuration_is_rejected();
    return failures == 0 ? 0 : 1;
}

/// The demo walks the transition table once: open on the third failure, refuse inside the window, admit
/// one trial, re-open on a failed trial, and close on a successful one.
void demo() {
    ManualClock clock;
    CircuitBreaker breaker(config_of(3, 1, Milliseconds{500}), clock.now());

    const auto report = [&breaker, &clock](std::string_view event) {
        const auto ms = std::chrono::duration_cast<Milliseconds>(clock.epoch.time_since_epoch());
        const std::string_view name = to_string(breaker.state());
        std::printf("  t=%4lld ms  %-26.*s state=%-9.*s failures=%zu opens=%zu\n",
                    static_cast<long long>(ms.count()), static_cast<int>(event.size()), event.data(),
                    static_cast<int>(name.size()), name.data(), breaker.consecutive_failures(),
                    breaker.opens());
    };

    std::printf("-- threshold 3 consecutive failures, 500 ms reset window --\n");
    report("start");
    for (int i = 1; i <= 3; ++i) {
        std::printf("  call admitted: %s\n", breaker.allow() ? "yes" : "no");
        breaker.record_failure();
        report("after a failure");
    }

    std::printf("\n-- open: allow() refuses, call() counts the refusal --\n");
    clock.advance(Milliseconds{250});
    std::printf("  allow() after 250 ms: %s\n", breaker.allow() ? "yes" : "no");
    std::printf("  call()  after 250 ms: %s\n",
                breaker.call([] { return true; }) ? "ran the operation" : "refused");
    report("after two refusals");

    std::printf("\n-- the window closes: one trial is admitted, and it fails --\n");
    clock.advance(Milliseconds{250});
    std::printf("  allow() after 500 ms: %s\n", breaker.allow() ? "yes" : "no");
    report("trial admitted");
    breaker.record_failure();
    report("trial failed");

    std::printf("\n-- the window closes again, and this trial succeeds --\n");
    clock.advance(Milliseconds{500});
    std::printf("  allow() after 500 ms: %s\n", breaker.allow() ? "yes" : "no");
    breaker.record_success();
    report("trial succeeded");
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

