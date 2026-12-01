/// @file
/// A scope guard: run one action when the scope exits, for every reason the scope can end --
/// normal completion, `return`, `break`, or an exception unwinding through it.
///
/// Why this is not just "call cleanup at the end":
///
/// * **Early returns.** `commit_or_rollback` has three exits; a hand-written cleanup is
///   needed at each, and the fourth one added later is the one that gets forgotten.
/// * **Exceptions.** A guard runs while the stack unwinds, which no `goto out;` pattern does.
/// * **Ownership is explicit.** Copying a guard would run the action twice, so it is
///   move-only; moving transfers the obligation and disarms the source.
/// * **Dismissal is the success path.** `dismiss()` turns "always roll back" into "roll back
///   unless we got to the end", which is the transaction idiom.
///
/// The action runs inside a destructor, so it must not throw: a destructor is implicitly
/// `noexcept`, and an exception escaping it calls `std::terminate`. That is the right
/// behaviour (bad cleanup must not mask the original exception), but it has to be a
/// deliberate choice.

#include <cstdio>
#include <string_view>
#include <utility>
#include <vector>

namespace ladder {

/// Runs `action` when destroyed, unless dismissed or moved from first.
template <class Action>
class ScopeGuard {
public:
    /// Stores the action; it runs at scope exit.
    explicit ScopeGuard(Action action) noexcept : action_(std::move(action)) {}

    /// Runs the action if this guard is still armed.
    ~ScopeGuard() {
        if (armed_) {
            action_();
        }
    }

    ScopeGuard(const ScopeGuard&) = delete;
    ScopeGuard& operator=(const ScopeGuard&) = delete;

    /// Transfers the obligation; the source is disarmed.
    ///
    /// why `noexcept`: a guard is typically created inside a function that may throw, and a
    /// move that could throw would make the guard unusable there.
    ScopeGuard(ScopeGuard&& other) noexcept
        : action_(std::move(other.action_)), armed_(std::exchange(other.armed_, false)) {}

    /// why deleted: a guard's identity *is* its scope. Allowing move-assignment would either
    /// run the overwritten action early or silently drop it, and both are surprise behaviour
    /// at exactly the moment the code is already doing something unusual.
    ScopeGuard& operator=(ScopeGuard&&) = delete;

    /// Cancels the action (the success path of a transaction).
    void dismiss() noexcept { armed_ = false; }

    /// Whether the action will still run.
    [[nodiscard]] bool armed() const noexcept { return armed_; }

private:
    Action action_;
    bool armed_ = true;
};

/// Deduces the action type so the guard can be created without naming it.
template <class Action>
[[nodiscard]] ScopeGuard<Action> make_scope_guard(Action action) noexcept {
    return ScopeGuard<Action>(std::move(action));
}

}  // namespace ladder

namespace {

int failures = 0;

/// Records a failed expectation without aborting the suite.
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

/// A named action type, so the guard's own traits can be asserted on.
struct Increment {
    int* counter = nullptr;
    void operator()() const noexcept { ++*counter; }
};

using Guard = ladder::ScopeGuard<Increment>;

static_assert(!std::is_copy_constructible_v<Guard>);
static_assert(!std::is_copy_assignable_v<Guard>);
static_assert(std::is_nothrow_move_constructible_v<Guard>);
static_assert(std::is_nothrow_destructible_v<Guard>);

void test_runs_on_scope_exit() {
    int calls = 0;
    {
        const auto guard = ladder::make_scope_guard([&calls] { ++calls; });
        check_eq(calls, 0, "the action must not run while the scope is alive");
    }
    check_eq(calls, 1, "the action runs exactly once at scope exit");
}

void test_dismissed_guard_does_not_run() {
    int calls = 0;
    {
        auto guard = ladder::make_scope_guard([&calls] { ++calls; });
        check(guard.armed(), "a fresh guard is armed");
        guard.dismiss();
        check(!guard.armed(), "dismiss() disarms the guard");
    }
    check_eq(calls, 0, "a dismissed guard runs nothing");
}

/// Throws on purpose: the guard must run while this frame unwinds.
void throw_from_a_nested_scope(int& calls) {
    const auto guard = ladder::make_scope_guard([&calls] { ++calls; });
    throw 42;
}

void test_runs_when_an_exception_unwinds_through_it() {
    int calls = 0;
    try {
        throw_from_a_nested_scope(calls);
        check(false, "the nested scope must throw");
    } catch (int value) {
        check_eq(value, 42, "the exception reaches the handler unchanged");
    }
    check_eq(calls, 1, "the guard ran during unwinding");
}

void test_nested_guards_run_last_in_first_out() {
    std::vector<int> order;
    {
        const auto outer = ladder::make_scope_guard([&order] { order.push_back(1); });
        const auto inner = ladder::make_scope_guard([&order] { order.push_back(2); });
    }
    check_eq(order.size(), std::size_t{2}, "both guards ran");
    check(order.size() == 2 && order[0] == 2 && order[1] == 1, "destruction is LIFO");
}

void test_move_transfers_the_obligation() {
    int calls = 0;
    {
        auto source = ladder::make_scope_guard([&calls] { ++calls; });
        auto target = std::move(source);
        check(!source.armed(), "the moved-from guard is disarmed");
        check(target.armed(), "the target guard is armed");
    }
    check_eq(calls, 1, "the action ran once, from the target");
}

/// The transaction idiom: roll back on every exit except the commit path.
int commit_or_rollback(bool should_fail, int& rollbacks) {
    // why not `const`: dismiss() mutates the guard, so the commit path needs a non-const one.
    auto guard = ladder::make_scope_guard([&rollbacks] { ++rollbacks; });

    if (should_fail) {
        return 1;  // early return -- no cleanup written by hand
    }
    guard.dismiss();
    return 0;
}

void test_dismissal_turns_rollback_into_commit() {
    int rollbacks = 0;
    check_eq(commit_or_rollback(false, rollbacks), 0, "the commit path returns 0");
    check_eq(rollbacks, 0, "the commit path does not roll back");
    check_eq(commit_or_rollback(true, rollbacks), 1, "the failure path returns 1");
    check_eq(rollbacks, 1, "the early return still rolled back");
}

int run_tests() {
    test_runs_on_scope_exit();
    test_dismissed_guard_does_not_run();
    test_runs_when_an_exception_unwinds_through_it();
    test_nested_guards_run_last_in_first_out();
    test_move_transfers_the_obligation();
    test_dismissal_turns_rollback_into_commit();
    return failures == 0 ? 0 : 1;
}

}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run_tests();

    if (selftest) {
        std::printf("%s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
        return status;
    }

    int log_lines = 0;
    {
        const auto guard = ladder::make_scope_guard([&log_lines] { ++log_lines; });
        std::printf("inside the scope, log_lines=%d\n", log_lines);
    }
    std::printf("after the scope, log_lines=%d\n", log_lines);
    return status;
}
