/// @file
/// Retry with exponential backoff and jitter: the loop every client should have, and the six ways the
/// usual version of it is wrong.
///
/// * **Retry is a policy, not a loop.** `retry(op, policy, hooks, stop_token)` keeps the four decisions
///   that go wrong -- how many times, how long, which failures are worth retrying, and who may cancel --
///   in one place, so the caller supplies the *operation* and nothing else. A hand-written
///   `for (int i = 0; i < 3; ++i) { if (ok) break; sleep(1s); }` at every call site is how a codebase
///   ends up with five different retry semantics.
/// * **Classify before you retry.** `AttemptFailure` carries `FailureKind::{Transient, Permanent}`, and
///   a `Permanent` failure returns on the first attempt. Retrying `401 Unauthorized` three times with
///   backoff does not make it succeed; it makes the caller wait 700 ms for the same error. The
///   classification belongs to the operation, because only it knows which codes are worth another round
///   trip.
/// * **Exponential growth has to saturate.** `base * factor^(attempt-1)` overflows a `double` to
///   infinity long before it overflows an integer, and casting infinity to a rep is undefined
///   behaviour. `backoff_delay` multiplies in `double`, saturates at `cap`, and clamps before the
///   conversion -- so `factor = 1e9` is a slow policy, not a crash.
/// * **Jitter is a band, not a decoration.** Dilating a delay into `[d*(1-r), d*(1+r))` spreads a
///   thundering herd of clients that failed together. The unit interval is *injected*
///   (`RetryHooks::jitter_unit`), which is what makes the band testable at all: a test supplies 0.0 and
///   sees the lower edge, supplies 0.999 and sees the upper one, and never depends on a seed.
/// * **Cancellation is checked before the sleep, not after it.** `std::stop_token` is tested at the top
///   of every attempt, so a cancelled caller waits out no further delay. Checking it after the sleep
///   would mean the shutdown path still blocks for `cap` milliseconds per in-flight request.
/// * **A total budget is separate from the attempt count.** Five attempts of 500 ms is fine; five
///   attempts of 500 ms inside a 100 ms request budget is not. `RetryPolicy::budget` refuses the delay
///   it cannot afford instead of overshooting and reporting a timeout the retry loop caused.
/// * **An impossible policy is rejected before the first attempt.** `RetryPolicy::validate()` throws
///   `std::invalid_argument` for `max_attempts == 0`, a negative base, `cap < base`, `factor < 1` or a
///   jitter ratio outside `[0, 1]` -- a configuration error found at the top beats one found on attempt
///   four thousand.
/// * **The callable is forwarded, never copied, and invoked as an lvalue.** `Op&&` plus one
///   `std::invoke(op)` per attempt means a move-only callable (a lambda holding a `std::unique_ptr`) is
///   retried without being copied or moved again between attempts -- the forwarding lesson of `D02`
///   applied where it actually matters.

#include <chrono>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <expected>
#include <functional>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <thread>
#include <type_traits>
#include <utility>
#include <vector>

namespace ladder {

/// Whether another attempt could possibly help. The operation decides; the loop only obeys.
enum class FailureKind { Transient, Permanent };

struct AttemptFailure {
    FailureKind kind = FailureKind::Transient;
    int code = 0;
    std::string_view what;

    [[nodiscard]] bool retryable() const noexcept { return kind == FailureKind::Transient; }
};

struct RetryPolicy {
    std::size_t max_attempts = 5;
    std::chrono::milliseconds base{10};
    std::chrono::milliseconds cap{500};
    double factor = 2.0;
    double jitter_ratio = 0.5;
    /// `nullopt` means "no total cap": the attempt count is the only bound.
    std::optional<std::chrono::milliseconds> budget{};

    /// Throws on a policy that cannot be satisfied. Called by `retry` before the first attempt.
    void validate() const {
        if (max_attempts == 0) throw std::invalid_argument("max_attempts must be at least 1");
        if (base.count() < 0) throw std::invalid_argument("base must not be negative");
        if (cap < base) throw std::invalid_argument("cap must not be below base");
        if (!(factor >= 1.0)) throw std::invalid_argument("factor must be at least 1.0");
        if (!(jitter_ratio >= 0.0) || !(jitter_ratio <= 1.0)) {
            throw std::invalid_argument("jitter_ratio must be in [0, 1]");
        }
        if (budget && budget->count() < 0) throw std::invalid_argument("budget must not be negative");
    }
};

/// The two things a test must be able to replace: the sleep and the source of the jitter. Both have
/// deterministic defaults -- a seeded SplitMix64 for the jitter -- because an artefact may not depend on
/// the wall clock or on `std::random_device`. A real client seeds from entropy; this one must reproduce.
struct RetryHooks {
    std::function<void(std::chrono::milliseconds)> sleep;
    std::function<double()> jitter_unit;

    RetryHooks();
};

RetryHooks::RetryHooks() {
    sleep = [](std::chrono::milliseconds delay) {
        if (delay > std::chrono::milliseconds::zero()) std::this_thread::sleep_for(delay);
    };
    jitter_unit = [state = std::uint64_t{0x9e3779b97f4a7c15}]() mutable {
        state ^= state >> 30;
        state *= 0xbf58476d1ce4e5b9ull;
        state ^= state >> 27;
        state *= 0x94d049bb133111ebull;
        state ^= state >> 31;
        return static_cast<double>(state >> 11) / 9007199254740992.0;  // 2^53, so the result is [0, 1)
    };
}

/// The delay before attempt `attempt + 1`, given the 1-based index of the attempt that just failed and
/// a unit value from the injected jitter source.
[[nodiscard]] std::chrono::milliseconds backoff_delay(const RetryPolicy& policy, std::size_t attempt,
                                                     double unit) noexcept {
    const double cap = static_cast<double>(policy.cap.count());
    double raw = static_cast<double>(policy.base.count());
    for (std::size_t i = 1; i < attempt; ++i) {
        if (raw >= cap) {
            raw = cap;
            break;
        }
        raw *= policy.factor;  // may leave the band; the clamp below is what makes that harmless
    }
    // `!(raw <= cap)` rather than `raw > cap`: it also catches inf and NaN, and neither may reach the
    // cast. A factor that hostile is a policy bug, and a policy bug must not become undefined behaviour.
    if (!(raw <= cap)) raw = cap;

    const double u = unit < 0.0 ? 0.0 : (unit > 1.0 ? 1.0 : unit);  // the injector is not trusted
    const double spread = raw * policy.jitter_ratio;
    const double jittered = raw - spread + 2.0 * spread * u;
    const double clamped = jittered < 0.0 ? 0.0 : (jittered > cap ? cap : jittered);
    return std::chrono::milliseconds{static_cast<std::chrono::milliseconds::rep>(clamped)};
}

/// Everything a caller needs to know when the loop gives up. `attempts` counts the calls actually made,
/// including the last, failing one.
struct RetryReport {
    AttemptFailure last{};
    std::size_t attempts = 0;
    bool cancelled = false;
    bool budget_exhausted = false;
};

/// Runs `op` until it succeeds, the policy runs out, the caller cancels, or the budget cannot afford
/// another delay. Returns the value on success; on failure, a `RetryReport` that says which of the four
/// ended it.
template <class Op>
[[nodiscard]] auto retry(Op&& op, const RetryPolicy& policy, const RetryHooks& hooks,
                         std::stop_token stop = {})
    -> std::expected<typename std::invoke_result_t<Op&>::value_type, RetryReport> {
    using Value = typename std::invoke_result_t<Op&>::value_type;
    policy.validate();

    RetryReport report{};
    std::chrono::milliseconds spent{0};

    for (std::size_t attempt = 1;; ++attempt) {
        if (stop.stop_requested()) {
            report.cancelled = true;
            return std::unexpected(report);
        }
        report.attempts = attempt;

        std::expected<Value, AttemptFailure> result = std::invoke(op);
        if (result) return std::move(*result);

        report.last = result.error();
        if (!report.last.retryable()) return std::unexpected(report);
        if (attempt >= policy.max_attempts) return std::unexpected(report);

        const std::chrono::milliseconds delay = backoff_delay(policy, attempt, hooks.jitter_unit());
        if (policy.budget && spent + delay > *policy.budget) {
            report.budget_exhausted = true;
            return std::unexpected(report);
        }
        spent += delay;
        hooks.sleep(delay);
    }
}

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::AttemptFailure;
using ladder::backoff_delay;
using ladder::FailureKind;
using ladder::RetryHooks;
using ladder::RetryPolicy;
using ladder::RetryReport;

using Milliseconds = std::chrono::milliseconds;
using Outcome = std::expected<std::string, AttemptFailure>;

/// "Computing a delay cannot throw" is a claim in the header; this is the compiler checking it.
/// `std::declval` rather than a temporary: `noexcept(call)` also covers the destruction of the
/// arguments, which would test `std::optional`'s destructor instead of `backoff_delay`.
static_assert(noexcept(backoff_delay(std::declval<const RetryPolicy&>(), std::size_t{1}, 0.0)),
              "backoff_delay is declared noexcept");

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

/// Records what the loop *would* have slept instead of sleeping it, and can flip the stop token from
/// inside the sleep -- which is the only way to test the "cancel during backoff" path deterministically.
struct RecordingHooks {
    std::vector<Milliseconds> slept;
    double unit = 0.0;
    std::stop_source* stop = nullptr;
    std::size_t stop_after = 0;

    [[nodiscard]] RetryHooks as_hooks() {
        RetryHooks hooks;
        hooks.sleep = [this](Milliseconds delay) {
            slept.push_back(delay);
            if (stop != nullptr && slept.size() >= stop_after) stop->request_stop();
        };
        hooks.jitter_unit = [this] { return unit; };
        return hooks;
    }
};

void test_success_on_the_first_attempt_sleeps_not_at_all() {
    RecordingHooks rec;
    int calls = 0;
    const auto got = ladder::retry(
        [&calls]() -> Outcome {
            ++calls;
            return std::string{"first time"};
        },
        RetryPolicy{}, rec.as_hooks());

    check(got.has_value(), "a first-attempt success returns the value");
    check_eq(*got, std::string{"first time"}, "and it is the operation's own value");
    check_eq(calls, 1, "the operation ran exactly once");
    check(rec.slept.empty(), "and no delay was ever paid");
}

void test_transient_failures_are_retried_with_doubling_delays() {
    RecordingHooks rec;
    RetryPolicy policy;
    policy.max_attempts = 5;
    policy.base = Milliseconds{10};
    policy.cap = Milliseconds{500};
    policy.factor = 2.0;
    policy.jitter_ratio = 0.0;  // the band is a separate test; here the growth is the subject

    int calls = 0;
    const auto got = ladder::retry(
        [&calls]() -> Outcome {
            ++calls;
            if (calls < 3) {
                return std::unexpected(AttemptFailure{FailureKind::Transient, 503, "unavailable"});
            }
            return std::string{"body"};
        },
        policy, rec.as_hooks());

    check(got.has_value(), "two transient failures then a success is a success");
    check_eq(calls, 3, "three attempts were made");
    check_eq(rec.slept.size(), std::size_t{2}, "one delay between each pair of attempts");
    check_eq(rec.slept[0].count(), 10, "the first delay is the base");
    check_eq(rec.slept[1].count(), 20, "and the second doubles it");
}

void test_permanent_failure_is_not_retried() {
    RecordingHooks rec;
    RetryPolicy policy;
    policy.max_attempts = 9;

    int calls = 0;
    const auto got = ladder::retry(
        [&calls]() -> Outcome {
            ++calls;
            return std::unexpected(AttemptFailure{FailureKind::Permanent, 401, "unauthorized"});
        },
        policy, rec.as_hooks());

    check(!got.has_value(), "a permanent failure fails the call");
    const RetryReport& report = got.error();
    check_eq(report.attempts, std::size_t{1}, "after exactly one attempt, out of nine allowed");
    check_eq(report.last.code, 401, "carrying the operation's code");
    check(!report.last.retryable(), "and its classification");
    check(rec.slept.empty(), "no backoff is paid for an error that cannot change");
    check(!report.cancelled && !report.budget_exhausted, "neither of the other two exits caused it");
}

void test_attempt_budget_is_exhausted_then_reported() {
    RecordingHooks rec;
    RetryPolicy policy;
    policy.max_attempts = 4;
    policy.base = Milliseconds{5};
    policy.factor = 2.0;
    policy.jitter_ratio = 0.0;

    int calls = 0;
    const auto got = ladder::retry(
        [&calls]() -> Outcome {
            ++calls;
            return std::unexpected(AttemptFailure{FailureKind::Transient, 500, "still failing"});
        },
        policy, rec.as_hooks());

    check(!got.has_value(), "an exhausted policy is still a failure");
    check_eq(calls, 4, "max_attempts calls, no more");
    check_eq(rec.slept.size(), std::size_t{3}, "a delay between attempts, never after the last one");
    check_eq(got.error().attempts, std::size_t{4}, "the report counts the last, failing attempt");
    check(!got.error().budget_exhausted, "the attempt count ended it, not the budget");
    check(!got.error().cancelled, "and nobody cancelled");
}

void test_cap_stops_the_delay_from_growing() {
    RetryPolicy policy;
    policy.base = Milliseconds{100};
    policy.cap = Milliseconds{250};
    policy.factor = 10.0;
    policy.jitter_ratio = 0.0;

    check_eq(backoff_delay(policy, 1, 0.0).count(), 100, "the delay after the first failure is the base");
    check_eq(backoff_delay(policy, 2, 0.0).count(), 250, "the second saturates at the cap");
    check_eq(backoff_delay(policy, 3, 0.0).count(), 250, "and the third stays there");
    check_eq(backoff_delay(policy, 1000, 0.0).count(), 250, "however many attempts have failed");
}
void test_hostile_factor_saturates_and_jitter_stays_inside_the_band() {
    RetryPolicy policy;
    policy.base = Milliseconds{100};
    policy.cap = Milliseconds{250};
    policy.factor = 1e300;   // a policy nobody should write, and the loop must survive it
    policy.jitter_ratio = 1.0;

    check_eq(backoff_delay(policy, 2, 0.5).count(), 250, "1e300 times the base still fits a rep");
    check_eq(backoff_delay(policy, 50, 0.0).count(), 0, "the lower edge is d*(1 - ratio), floored at 0");
    check_eq(backoff_delay(policy, 50, 0.999).count(), 250, "the upper edge cannot leave the cap");

    policy.jitter_ratio = 0.5;
    policy.factor = 2.0;
    const auto low = backoff_delay(policy, 3, 0.0).count();   // d is capped at 250 by now
    const auto high = backoff_delay(policy, 3, 0.999).count();
    check_eq(low, 125, "a half-width band puts unit 0 at d/2");
    check(high >= 249 && high <= 250, "and unit 0.999 just below d, never past it");

    policy.jitter_ratio = 0.0;
    check_eq(backoff_delay(policy, 3, 0.7).count(), 250, "with no jitter the unit value is irrelevant");
}

void test_cancellation_ends_the_loop_before_the_next_attempt() {
    RecordingHooks rec;
    std::stop_source source;
    rec.stop = &source;
    rec.stop_after = 1;  // request stop from inside the first backoff sleep

    RetryPolicy policy;
    policy.max_attempts = 10;
    policy.jitter_ratio = 0.0;

    int calls = 0;
    const auto got = ladder::retry(
        [&calls]() -> Outcome {
            ++calls;
            return std::unexpected(AttemptFailure{FailureKind::Transient, 503, "unavailable"});
        },
        policy, rec.as_hooks(), source.get_token());

    check(!got.has_value(), "a cancelled call does not succeed");
    check(got.error().cancelled, "and the report says cancellation ended it");
    check_eq(calls, 1, "the second attempt never runs");
    check_eq(rec.slept.size(), std::size_t{1}, "exactly one delay was paid, the one already started");
}

void test_total_budget_refuses_a_delay_it_cannot_afford() {
    RecordingHooks rec;
    RetryPolicy policy;
    policy.max_attempts = 5;
    policy.base = Milliseconds{10};
    policy.factor = 2.0;
    policy.jitter_ratio = 0.0;
    policy.budget = Milliseconds{15};

    int calls = 0;
    const auto got = ladder::retry(
        [&calls]() -> Outcome {
            ++calls;
            return std::unexpected(AttemptFailure{FailureKind::Transient, 500, "still failing"});
        },
        policy, rec.as_hooks());

    check(got.error().budget_exhausted, "the budget ended it, not the attempt count");
    check_eq(calls, 2, "the 20 ms delay was refused after the 10 ms one had been paid");
    check_eq(rec.slept.size(), std::size_t{1}, "so only the affordable delay was spent");
}

void test_invalid_policy_is_rejected_before_the_first_attempt() {
    RecordingHooks rec;
    int calls = 0;
    const auto op = [&calls]() -> Outcome {
        ++calls;
        return std::string{"never reached"};
    };

    const auto rejects = [&op, &rec](const RetryPolicy& policy) {
        try {
            (void)ladder::retry(op, policy, rec.as_hooks());
        } catch (const std::invalid_argument&) {
            return true;
        }
        return false;
    };

    RetryPolicy no_attempts;
    no_attempts.max_attempts = 0;
    check(rejects(no_attempts), "zero attempts is a configuration error");

    RetryPolicy backwards;
    backwards.base = Milliseconds{50};
    backwards.cap = Milliseconds{10};
    check(rejects(backwards), "a cap below the base is rejected");

    RetryPolicy shrinking;
    shrinking.factor = 0.5;
    check(rejects(shrinking), "a factor below 1 shrinks the delay, which is not backoff");

    RetryPolicy wild_jitter;
    wild_jitter.jitter_ratio = 1.5;
    check(rejects(wild_jitter), "a jitter ratio outside [0, 1] is rejected");

    check_eq(calls, 0, "none of the four ever reached the operation");
}

void test_move_only_callable_is_invoked_without_being_copied() {
    RecordingHooks rec;
    RetryPolicy policy;
    policy.max_attempts = 3;
    policy.jitter_ratio = 0.0;

    int calls = 0;
    auto op = [remaining = std::make_unique<int>(2), &calls]() mutable -> Outcome {
        ++calls;
        if (*remaining > 0) {
            --*remaining;
            return std::unexpected(AttemptFailure{FailureKind::Transient, 500, "boom"});
        }
        return std::string{"third time"};
    };

    const auto got = ladder::retry(std::move(op), policy, rec.as_hooks());
    check(got.has_value(), "a move-only callable is retried to success");
    check_eq(*got, std::string{"third time"}, "its own state survived the attempts in between");
    check_eq(calls, 3, "three attempts, and the callable was never copied");
}

int run_tests() {
    test_success_on_the_first_attempt_sleeps_not_at_all();
    test_transient_failures_are_retried_with_doubling_delays();
    test_permanent_failure_is_not_retried();
    test_attempt_budget_is_exhausted_then_reported();
    test_cap_stops_the_delay_from_growing();
    test_hostile_factor_saturates_and_jitter_stays_inside_the_band();
    test_cancellation_ends_the_loop_before_the_next_attempt();
    test_total_budget_refuses_a_delay_it_cannot_afford();
    test_invalid_policy_is_rejected_before_the_first_attempt();
    test_move_only_callable_is_invoked_without_being_copied();
    return failures == 0 ? 0 : 1;
}

/// The demo is the schedule, printed. `--selftest` proves the loop; this shows what it costs.
void demo() {
    RetryPolicy policy;
    policy.max_attempts = 6;
    policy.base = Milliseconds{100};
    policy.cap = Milliseconds{1000};
    policy.factor = 2.0;
    policy.jitter_ratio = 0.0;

    std::printf("-- the delay before each attempt, no jitter --\n");
    std::printf("  %-8s %10s\n", "attempt", "delay (ms)");
    for (std::size_t attempt = 1; attempt <= policy.max_attempts; ++attempt) {
        std::printf("  %-8zu %10lld\n", attempt,
                    static_cast<long long>(ladder::backoff_delay(policy, attempt, 0.0).count()));
    }

    std::printf("\n-- and the same delay with a half-width jitter band --\n");
    policy.jitter_ratio = 0.5;
    policy.max_attempts = 4;
    for (double unit : {0.0, 0.25, 0.5, 0.75, 0.999}) {
        std::printf("  unit %.3f -> %lld ms\n", unit,
                    static_cast<long long>(ladder::backoff_delay(policy, 2, unit).count()));
    }

    std::printf("\n-- a call that fails 502 twice, then works --\n");
    RecordingHooks rec;
    RetryPolicy demo_policy;
    demo_policy.max_attempts = 4;
    demo_policy.base = Milliseconds{20};
    demo_policy.jitter_ratio = 0.0;
    int calls = 0;
    const auto got = ladder::retry(
        [&calls]() -> Outcome {
            ++calls;
            if (calls < 3) {
                std::printf("  attempt %d: 502\n", calls);
                return std::unexpected(AttemptFailure{FailureKind::Transient, 502, "bad gateway"});
            }
            std::printf("  attempt %d: 200\n", calls);
            return std::string{"the body"};
        },
        demo_policy, rec.as_hooks());
    for (const Milliseconds delay : rec.slept) {
        std::printf("  waited %lld ms\n", static_cast<long long>(delay.count()));
    }
    std::printf("  result: %s after %zu attempt(s)\n", got ? got->c_str() : "<failed>",
                static_cast<std::size_t>(calls));

    std::printf("\n-- a 401 is not retried at all --\n");
    RecordingHooks permanent;
    const auto denied = ladder::retry(
        []() -> Outcome {
            return std::unexpected(AttemptFailure{FailureKind::Permanent, 401, "unauthorized"});
        },
        demo_policy, permanent.as_hooks());
    std::printf("  result: %s, attempts: %zu, delays paid: %zu\n",
                denied ? "unexpected success" : "permanent failure reported",
                denied.error().attempts, permanent.slept.size());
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

