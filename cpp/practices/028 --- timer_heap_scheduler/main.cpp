/// @file
/// A single-threaded timer scheduler built on a min-heap of absolute deadlines.
///
/// `examples/watchdog.cpp` sleeps for a *relative* timeout and re-checks afterwards, which is exactly
/// the shape that drifts: every spurious wake-up and every late `wait_for` return pushes the next
/// deadline further out. The fix is not a smarter sleep — it is storing **absolute** `time_point`s in
/// a heap and always waiting until the earliest one, so "how late were we" never accumulates.
///
/// * **Absolute deadlines, `wait_until`, never `wait_for`.** `wait_for(x)` starts a fresh `x` from
///   now, so a spurious wake-up silently extends the timer. `cv_.wait_until(lock, due)` re-checks
///   against a fixed point in time and is therefore immune to both spurious wake-ups and early
///   returns.
/// * **The heap stores "intents", so `cancel` is lazy and O(1).** Removing an arbitrary element from a
///   binary heap is O(n); marking the id in a set and skipping it when it surfaces is O(1), and the
///   heap slot is reclaimed at its deadline. `pending()` therefore includes cancelled-but-not-yet-due
///   entries, which is stated rather than hidden.
/// * **Ids are never reused.** A monotonic counter means a stale `TimerId` from a cancelled timer can
///   never hit a newer timer, so no generation/tag field is needed.
/// * **Repeating timers are fixed-rate, not fixed-delay.** Re-arming at `due + interval` keeps the
///   average rate correct when a callback runs long; a run of missed ticks is collapsed instead of
///   replayed, which is the difference between a heartbeat and a catch-up storm.
/// * **Callbacks run with the lock released, and their exceptions are counted, not propagated.** Here
///   the policy is the opposite of the event bus in item 027, and deliberately so: a timer callback has
///   no caller to throw at, and a scheduler thread that dies takes every future timer with it. The
///   failure is recorded in `failures()` instead of vanishing.
/// * **`stop()` discards pending timers.** A timer is a future intent, not accepted work, so unlike a
///   thread pool there is nothing to drain — joining quickly matters more than honouring a deadline
///   nobody is waiting for.

#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstdio>
#include <cstdint>
#include <functional>
#include <mutex>
#include <queue>
#include <stdexcept>
#include <string>
#include <string_view>
#include <thread>
#include <unordered_set>
#include <utility>
#include <vector>

namespace ladder {

using Clock = std::chrono::steady_clock;
using TimerId = std::uint64_t;

class TimerScheduler {
public:
    using Callback = std::function<void()>;

    TimerScheduler() { thread_ = std::thread([this] { loop(); }); }

    ~TimerScheduler() { stop(); }

    TimerScheduler(const TimerScheduler&) = delete;
    TimerScheduler& operator=(const TimerScheduler&) = delete;

    /// Runs `callback` once, `delay` from now. Zero (or negative) means "as soon as possible".
    TimerId schedule(std::chrono::milliseconds delay, Callback callback) {
        return schedule_internal(Clock::now() + delay, std::move(callback),
                                 std::chrono::milliseconds::zero());
    }

    /// Runs `callback` once at an absolute time. Useful when a deadline is computed elsewhere.
    TimerId schedule_at(Clock::time_point due, Callback callback) {
        return schedule_internal(due, std::move(callback), std::chrono::milliseconds::zero());
    }

    /// Runs `callback` every `interval` until cancelled, at fixed rate.
    TimerId schedule_every(std::chrono::milliseconds interval, Callback callback) {
        if (interval.count() <= 0) throw std::invalid_argument("interval must be positive");
        return schedule_internal(Clock::now() + interval, std::move(callback), interval);
    }

    /// O(1): the id is remembered and the entry is skipped when it surfaces.
    bool cancel(TimerId id) {
        const std::lock_guard<std::mutex> lock(mutex_);
        if (done_ids_.count(id) > 0 || cancelled_ids_.count(id) > 0) return false;
        cancelled_ids_.insert(id);
        cv_.notify_all();  // re-evaluate: the cancelled entry may be the one we are waiting for
        return true;
    }

    /// Discards everything still pending and joins the timer thread. Idempotent.
    void stop() {
        {
            const std::lock_guard<std::mutex> lock(mutex_);
            if (stopping_) return;
            stopping_ = true;
            heap_ = {};  // a pending timer is an intent, not a promise: discard it
            cancelled_ids_.clear();
        }
        cv_.notify_all();
        if (thread_.joinable()) thread_.join();
    }

    [[nodiscard]] std::uint64_t fired() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return fired_;
    }
    [[nodiscard]] std::uint64_t failures() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return failures_;
    }
    [[nodiscard]] std::uint64_t cancelled() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return cancelled_;
    }
    /// Entries still in the heap, including cancelled ones whose deadline has not arrived yet.
    [[nodiscard]] std::size_t pending() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return heap_.size();
    }
    [[nodiscard]] bool stopping() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return stopping_;
    }

private:
    struct Entry {
        Clock::time_point due;
        TimerId id;
        std::chrono::milliseconds interval;  // zero == one-shot
        Callback callback;
    };

    struct LaterFirst {
        bool operator()(const Entry& left, const Entry& right) const {
            return left.due > right.due;  // std::priority_queue is a max-heap: invert for earliest
        }
    };

    TimerId schedule_internal(Clock::time_point due, Callback callback,
                              std::chrono::milliseconds interval) {
        if (!callback) throw std::invalid_argument("a timer needs a callback");
        const std::lock_guard<std::mutex> lock(mutex_);
        if (stopping_) throw std::logic_error("scheduler is stopping");
        const TimerId id = next_id_++;
        heap_.push(Entry{due, id, interval, std::move(callback)});
        cv_.notify_all();  // the new entry may be earlier than whatever we are waiting for
        return id;
    }

    void loop();

    mutable std::mutex mutex_;
    std::condition_variable cv_;
    std::priority_queue<Entry, std::vector<Entry>, LaterFirst> heap_;
    std::unordered_set<TimerId> cancelled_ids_;
    std::unordered_set<TimerId> done_ids_;  // ids that already ran, so cancel() can answer honestly
    std::thread thread_;
    TimerId next_id_ = 1;
    std::uint64_t fired_ = 0;
    std::uint64_t failures_ = 0;
    std::uint64_t cancelled_ = 0;
    bool stopping_ = false;
};

inline void TimerScheduler::loop() {
    std::unique_lock<std::mutex> lock(mutex_);
    while (!stopping_) {
        if (heap_.empty()) {
            cv_.wait(lock, [this] { return stopping_ || !heap_.empty(); });
            continue;
        }

        const Clock::time_point due = heap_.top().due;
        if (Clock::now() < due) {
            // Absolute deadline: a spurious wake-up just runs this loop again, it never extends it.
            cv_.wait_until(lock, due);
            continue;  // re-read heap_.top(): an earlier timer may have arrived while we waited
        }

        Entry entry = heap_.top();  // copy out, then pop: the entry must survive running unlocked
        heap_.pop();

        if (cancelled_ids_.erase(entry.id) > 0) {  // lazy cancellation, paid for here
            done_ids_.insert(entry.id);
            ++cancelled_;
            continue;
        }

        lock.unlock();
        bool ok = true;
        try {
            entry.callback();  // user code, no lock held: it may schedule or cancel
        } catch (...) {
            ok = false;  // recorded below; a throwing callback must not take the thread down
        }
        lock.lock();

        if (ok) {
            ++fired_;
        } else {
            ++failures_;
        }

        if (entry.interval.count() > 0 && !stopping_) {
            entry.due += entry.interval;  // fixed rate: keep the phase instead of restarting it
            const Clock::time_point now = Clock::now();
            if (entry.due <= now) {
                // We fell behind: skip the missed ticks rather than firing them back to back.
                entry.due = now + entry.interval;
            }
            heap_.push(std::move(entry));
        } else {
            done_ids_.insert(entry.id);
        }
    }
}

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::Clock;
using ladder::TimerId;
using ladder::TimerScheduler;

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

/// Bounded waiting for a condition, *not* "sleep and hope": the loop gives up and fails the check.
template <class Predicate>
bool wait_until(Predicate done, std::chrono::milliseconds timeout = std::chrono::seconds(5)) {
    const Clock::time_point deadline = Clock::now() + timeout;
    while (!done()) {
        if (Clock::now() >= deadline) return false;
        std::this_thread::sleep_for(std::chrono::milliseconds(1));
    }
    return true;
}

std::chrono::milliseconds ms_since(Clock::time_point start) {
    return std::chrono::duration_cast<std::chrono::milliseconds>(Clock::now() - start);
}

void test_timer_never_fires_early() {
    TimerScheduler scheduler;
    std::mutex mutex;
    std::vector<Clock::time_point> fired_at;

    const Clock::time_point start = Clock::now();
    const auto delay = std::chrono::milliseconds(30);
    const Clock::time_point due = start + delay;
    scheduler.schedule(delay, [&mutex, &fired_at] {
        const std::lock_guard<std::mutex> lock(mutex);
        fired_at.push_back(Clock::now());
    });

    check(wait_until([&mutex, &fired_at] {
              const std::lock_guard<std::mutex> lock(mutex);
              return fired_at.size() == 1;
          }),
          "the timer fired");

    const std::lock_guard<std::mutex> lock(mutex);
    check(fired_at[0] >= due, "and never earlier than its deadline");
    check_eq(scheduler.fired(), std::uint64_t{1}, "the fired counter agrees");
    check_eq(scheduler.pending(), std::size_t{0}, "and the heap is empty again");
}

void test_timers_fire_in_deadline_order() {
    TimerScheduler scheduler;
    std::mutex mutex;
    std::vector<std::string> order;

    const auto record = [&mutex, &order](const char* label) {
        return [&mutex, &order, label] {
            const std::lock_guard<std::mutex> lock(mutex);
            order.emplace_back(label);
        };
    };
    scheduler.schedule(std::chrono::milliseconds(90), record("last"));
    scheduler.schedule(std::chrono::milliseconds(25), record("first"));
    scheduler.schedule(std::chrono::milliseconds(55), record("middle"));

    check(wait_until([&mutex, &order] {
              const std::lock_guard<std::mutex> lock(mutex);
              return order.size() == 3;
          }),
          "all three fired");

    const std::lock_guard<std::mutex> lock(mutex);
    check_eq(order.size(), std::size_t{3}, "three callbacks");
    check_eq(order[0], std::string{"first"}, "the 25 ms timer ran first, whatever the insert order");
    check_eq(order[1], std::string{"middle"}, "then the 55 ms one");
    check_eq(order[2], std::string{"last"}, "then the 90 ms one");
}

void test_cancel_before_deadline_skips_the_callback() {
    TimerScheduler scheduler;
    std::atomic<int> calls{0};

    const TimerId id = scheduler.schedule(std::chrono::milliseconds(40), [&calls] { ++calls; });
    check(scheduler.cancel(id), "cancel() accepted a live timer");
    check(!scheduler.cancel(id), "and refuses to cancel the same timer twice");
    check(scheduler.pending() >= 1, "the entry is still in the heap: cancellation is lazy");
    check(wait_until([&scheduler] { return scheduler.pending() == 0; }),
          "the slot is reclaimed when its deadline arrives");
    check_eq(calls.load(), 0, "the callback never ran");
    check_eq(scheduler.cancelled(), std::uint64_t{1}, "and the cancellation was counted");
}

void test_cancel_from_inside_the_callback() {
    TimerScheduler scheduler;
    std::atomic<int> ticks{0};
    std::atomic<TimerId> id{0};

    id = scheduler.schedule_every(std::chrono::milliseconds(5), [&scheduler, &ticks, &id] {
        if (++ticks == 3) {
            const TimerId self = id.load();
            if (self != 0) scheduler.cancel(self);  // a repeating timer stopping itself
        }
    });

    check(wait_until([&scheduler] {
              return scheduler.pending() == 0 && scheduler.cancelled() == 1;
          }),
          "the repeating timer cancelled itself and left the heap");
    check_eq(ticks.load(), 3, "it ran exactly three times");
    check(!scheduler.cancel(id.load()), "and cancelling it again is refused");
}

void test_callback_may_schedule_another_timer() {
    TimerScheduler scheduler;
    std::mutex mutex;
    std::vector<std::string> order;

    scheduler.schedule(std::chrono::milliseconds(5), [&scheduler, &mutex, &order] {
        {
            const std::lock_guard<std::mutex> lock(mutex);
            order.emplace_back("outer");
        }
        scheduler.schedule(std::chrono::milliseconds(5), [&mutex, &order] {
            const std::lock_guard<std::mutex> lock(mutex);
            order.emplace_back("inner");
        });
    });

    check(wait_until([&mutex, &order] {
              const std::lock_guard<std::mutex> lock(mutex);
              return order.size() == 2;
          }),
          "the cascaded timer fired too");

    const std::lock_guard<std::mutex> lock(mutex);
    check_eq(order[0], std::string{"outer"}, "the outer timer ran first");
    check_eq(order[1], std::string{"inner"}, "then the one it scheduled");
    check_eq(scheduler.fired(), std::uint64_t{2}, "two callbacks, no lock held during either");
}

void test_throwing_callback_is_counted_and_the_scheduler_survives() {
    TimerScheduler scheduler;
    std::atomic<int> survivors{0};

    scheduler.schedule(std::chrono::milliseconds(5),
                       [] { throw std::runtime_error("timer blew up"); });
    scheduler.schedule(std::chrono::milliseconds(15), [&survivors] { ++survivors; });

    check(wait_until([&scheduler] { return scheduler.fired() >= 1 && scheduler.failures() >= 1; }),
          "the throwing timer failed and the good one ran");
    check_eq(survivors.load(), 1, "a throwing callback does not stop the scheduler thread");
    check(!scheduler.stopping(), "the scheduler is still running");
}

void test_repeating_timer_keeps_its_rate() {
    constexpr auto kInterval = std::chrono::milliseconds(10);
    constexpr int kTicks = 5;

    TimerScheduler scheduler;
    std::mutex mutex;
    std::vector<Clock::time_point> stamps;
    std::atomic<TimerId> id{0};

    const Clock::time_point start = Clock::now();
    id = scheduler.schedule_every(kInterval, [&mutex, &stamps, &id, &scheduler] {
        {
            const std::lock_guard<std::mutex> lock(mutex);
            stamps.push_back(Clock::now());
            if (stamps.size() < static_cast<std::size_t>(kTicks)) return;
        }
        const TimerId self = id.load();
        if (self != 0) scheduler.cancel(self);
    });

    check(wait_until([&mutex, &stamps] {
              const std::lock_guard<std::mutex> lock(mutex);
              return stamps.size() >= kTicks;
          }),
          "the heartbeat fired five times");

    const std::lock_guard<std::mutex> lock(mutex);
    bool each_tick_on_time = true;
    for (int tick = 0; tick < kTicks; ++tick) {
        // Fixed rate: tick n is never *earlier* than start + (n+1) * interval.
        const Clock::time_point earliest =
            start + std::chrono::duration_cast<Clock::duration>(kInterval * (tick + 1));
        if (stamps[static_cast<std::size_t>(tick)] < earliest) each_tick_on_time = false;
    }
    check(each_tick_on_time, "no tick ran ahead of the schedule it belongs to");

    const auto span = ms_since(start);
    check(span >= kInterval * (kTicks - 1), "four intervals really elapsed across five ticks");
    check(span < std::chrono::milliseconds(2000), "and the schedule did not run away");
}

void test_stop_discards_pending_timers() {
    TimerScheduler scheduler;
    std::atomic<int> calls{0};

    scheduler.schedule(std::chrono::seconds(30), [&calls] { ++calls; });
    scheduler.schedule_every(std::chrono::seconds(30), [&calls] { ++calls; });
    check_eq(scheduler.pending(), std::size_t{2}, "two timers are waiting");

    scheduler.stop();
    check(scheduler.stopping(), "stop() flipped the flag");
    check_eq(scheduler.pending(), std::size_t{0}, "and discarded the pending intents");
    check_eq(calls.load(), 0, "nothing ran");
    scheduler.stop();  // idempotent: no double join
    check_eq(scheduler.fired(), std::uint64_t{0}, "still nothing ran");
}

void test_scheduling_after_stop_is_refused() {
    TimerScheduler scheduler;
    scheduler.stop();

    bool refused = false;
    try {
        scheduler.schedule(std::chrono::milliseconds(1), [] {});
    } catch (const std::logic_error&) {
        refused = true;
    }
    check(refused, "a stopped scheduler refuses new timers instead of accepting a dead one");

    TimerScheduler other;
    bool zero_interval_rejected = false;
    try {
        other.schedule_every(std::chrono::milliseconds(0), [] {});
    } catch (const std::invalid_argument&) {
        zero_interval_rejected = true;
    }
    check(zero_interval_rejected, "a zero-interval repeating timer is rejected");

    bool empty_callback_rejected = false;
    try {
        other.schedule(std::chrono::milliseconds(1), TimerScheduler::Callback{});
    } catch (const std::invalid_argument&) {
        empty_callback_rejected = true;
    }
    check(empty_callback_rejected, "a timer without a callback is rejected");
}

int run_tests() {
    test_timer_never_fires_early();
    test_timers_fire_in_deadline_order();
    test_cancel_before_deadline_skips_the_callback();
    test_cancel_from_inside_the_callback();
    test_callback_may_schedule_another_timer();
    test_throwing_callback_is_counted_and_the_scheduler_survives();
    test_repeating_timer_keeps_its_rate();
    test_stop_discards_pending_timers();
    test_scheduling_after_stop_is_refused();
    return failures == 0 ? 0 : 1;
}

void demo() {
    std::printf("timer_heap_scheduler: absolute deadlines, one thread, no drift\n");

    TimerScheduler scheduler;
    std::mutex mutex;
    std::vector<std::string> log;
    const Clock::time_point start = Clock::now();

    const auto note = [&mutex, &log, start](const char* label) {
        return [&mutex, &log, start, label] {
            const std::lock_guard<std::mutex> lock(mutex);
            char line[64];
            const auto at =
                std::chrono::duration_cast<std::chrono::milliseconds>(Clock::now() - start);
            std::snprintf(line, sizeof line, "  +%4lld ms  %s", static_cast<long long>(at.count()),
                          label);
            log.emplace_back(line);
        };
    };

    scheduler.schedule(std::chrono::milliseconds(200), note("one-shot (200 ms)"));
    scheduler.schedule(std::chrono::milliseconds(100), note("one-shot (100 ms)"));
    const TimerId beat = scheduler.schedule_every(std::chrono::milliseconds(50), note("heartbeat"));
    const TimerId doomed = scheduler.schedule(std::chrono::milliseconds(150), note("cancelled"));

    std::printf("  cancelling the 150 ms timer (id %llu): %s\n",
                static_cast<unsigned long long>(doomed),
                scheduler.cancel(doomed) ? "accepted" : "refused");

    wait_until([&mutex, &log] {
        const std::lock_guard<std::mutex> lock(mutex);
        return log.size() >= 8;
    });
    scheduler.cancel(beat);
    scheduler.stop();

    const std::lock_guard<std::mutex> lock(mutex);
    for (const std::string& line : log) std::printf("%s\n", line.c_str());
    std::printf("  fired=%llu cancelled=%llu failures=%llu pending=%zu\n",
                static_cast<unsigned long long>(scheduler.fired()),
                static_cast<unsigned long long>(scheduler.cancelled()),
                static_cast<unsigned long long>(scheduler.failures()), scheduler.pending());
    std::printf("  note: the heartbeat keeps a fixed phase, and the cancelled timer never appears\n");
}

}  // namespace

int main(int argc, char** argv) {
    if (argc > 1 && std::string_view(argv[1]) == "--selftest") {
        const int rc = run_tests();
        if (rc == 0) std::printf("all timer_heap_scheduler tests passed\n");
        return rc;
    }
    if (argc > 1 && std::string_view(argv[1]) == "--help") {
        std::printf("usage: %s [--selftest|--help]\n", argv[0]);
        return 0;
    }
    demo();
    return 0;
}
