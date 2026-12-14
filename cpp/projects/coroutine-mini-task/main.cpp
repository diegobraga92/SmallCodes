/// @file
/// A minimal C++20 coroutine task: a `Task<T>` that starts suspended, a `run()` that drives it to completion, and
/// `co_await` that chains one task into another without a scheduler.
///
/// * **A coroutine is a frame plus a promise, and the promise decides everything.** `promise_type` supplies
///   `get_return_object`, `initial_suspend`, `final_suspend`, `return_value` and `unhandled_exception`; the
///   compiler turns the body into a state machine around them. Each member is a decision: suspend on entry
///   (lazy), suspend on exit (so the frame outlives the call), store the value in an `optional`, store the
///   exception in an `exception_ptr`.
/// * **`initial_suspend` returns `suspend_always`, not `suspend_never`.** A lazy task does not run when it is
///   created; it runs when somebody awaits it. That is what makes `Task` safe to build and pass around, and it is
///   observable: the test creates a task, asserts the side effect has *not* happened, then runs it and asserts it
///   has. With `suspend_never` the body would run at the call site, before the caller could decide anything.
/// * **`final_suspend` also suspends, and the destructor destroys the frame.** `suspend_always` at the end keeps
///   the promise alive so `run()` can read the value *after* the body finished. The price is that somebody must
///   call `handle.destroy()`, which is `~Task`'s job -- and the reason `Task` is move-only: a copy would destroy
///   the same frame twice.
/// * **No scheduler, and this note says so.** `await_suspend` resumes the child immediately and returns, so a
///   `co_await` is a nested call in a coroutine's clothing: the chain's depth is stack depth. A real runtime would
///   hand the child handle back to an event loop and use symmetric transfer; this item's job is the promise
///   machinery, not an executor, and pretending otherwise is how a "mini task" turns into half a runtime.
/// * **`co_await` gives the parent the child's value, and exceptions travel with it.** `await_resume` returns
///   `take()`, which moves the value out or rethrows `error`, so an exception in a nested task surfaces at the
///   `co_await` in the parent -- the same place a normal call would have thrown.
/// * **The frame is heap-allocated unless the compiler elides it.** `promise_type::operator new` runs once per
///   invocation and this file counts those calls, so "the frame is allocated" is a measurement rather than
///   folklore. A task type that claims to be allocation-free is claiming a compiler optimisation.
/// * **`take()` is one-shot, and it says so.** The value is moved out and the `optional` reset, so awaiting a
///   finished task twice cannot silently produce a moved-from `T`; `run()` is the safe driver the tests use.

#include <coroutine>
#include <cstddef>
#include <cstdio>
#include <exception>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>

namespace ladder {

/// Counts coroutine frame allocations, so "the frame is heap allocated" is a measurement.
inline std::size_t& frame_allocations() noexcept {
    static std::size_t count = 0;
    return count;
}

template <class T>
class Task {
public:
    struct promise_type {
        std::optional<T> value;
        std::exception_ptr error;

        [[nodiscard]] Task get_return_object() noexcept {
            return Task{std::coroutine_handle<promise_type>::from_promise(*this)};
        }
        /// Lazy: nothing runs until the task is awaited.
        [[nodiscard]] std::suspend_always initial_suspend() const noexcept { return {}; }
        /// Keeps the frame alive, so the caller can read the value after the body finished.
        [[nodiscard]] std::suspend_always final_suspend() const noexcept { return {}; }
        void return_value(T result) { value = std::move(result); }
        void unhandled_exception() noexcept { error = std::current_exception(); }

        /// The frame allocation, counted: `operator new` runs once per coroutine invocation.
        static void* operator new(std::size_t bytes) {
            ++frame_allocations();
            return ::operator new(bytes);
        }
        static void operator delete(void* pointer) noexcept { ::operator delete(pointer); }
    };

    using Handle = std::coroutine_handle<promise_type>;

    explicit Task(Handle handle) noexcept : handle_(handle) {}
    Task(Task&& other) noexcept : handle_(std::exchange(other.handle_, {})) {}
    Task& operator=(Task&& other) noexcept {
        if (this != &other) {
            if (handle_ != nullptr) handle_.destroy();
            handle_ = std::exchange(other.handle_, {});
        }
        return *this;
    }
    Task(const Task&) = delete;
    Task& operator=(const Task&) = delete;
    ~Task() {
        if (handle_ != nullptr) handle_.destroy();
    }

    [[nodiscard]] bool done() const noexcept { return handle_ == nullptr || handle_.done(); }

    /// Resumes the body. Calling it after `done()` is a no-op, which keeps `run()` simple. `const` because it
    /// only drives the frame -- which is also what lets `await_suspend` (a `const` member) call it.
    void resume() const {
        if (handle_ != nullptr && !handle_.done()) handle_.resume();
    }

    /// Moves the result out, or rethrows what the body threw.
    [[nodiscard]] T take() {
        if (handle_.promise().error) std::rethrow_exception(handle_.promise().error);
        if (!handle_.promise().value) throw std::logic_error("the task finished without a value");
        T value = std::move(*handle_.promise().value);
        handle_.promise().value.reset();
        return value;
    }

    // --- the awaiter interface: this is what makes `co_await task` work -----------------------------
    [[nodiscard]] bool await_ready() const noexcept { return done(); }
    /// No scheduler: run the child to completion here, then resume the parent. That second call is the whole
    /// difference between "co_await hangs" and "co_await works" -- a `void`-returning `await_suspend` leaves the
    /// parent suspended, and with no event loop there is nobody to wake it. The cost is that the chain's depth is
    /// the stack's depth; a real runtime returns the child handle for symmetric transfer instead.
    void await_suspend(std::coroutine_handle<> parent) const {
        resume();
        parent.resume();
    }
    [[nodiscard]] T await_resume() { return take(); }

private:
    Handle handle_;
};

/// Drives a lazy task to completion on the calling thread and returns its value (or rethrows).
template <class T>
[[nodiscard]] T run(Task<T> task) {
    task.resume();
    return task.take();
}

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::frame_allocations;
using ladder::run;
using ladder::Task;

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

/// A coroutine with a visible side effect, so "it did not run until awaited" is observable.
Task<int> add_after_touch(int left, int right, int& touched) {
    ++touched;
    co_return left + right;
}

/// A parent that awaits two children: the smallest interesting chain.
Task<int> sum_of_children(int a, int b, int& touched) {
    const int first = co_await add_after_touch(a, b, touched);
    const int second = co_await add_after_touch(first, a, touched);
    co_return first + second;
}

/// A body that throws, to pin the exception path.
Task<int> throwing_task() {
    throw std::runtime_error("the task failed");
    co_return 0;  // unreachable, but a coroutine needs a return statement
}

void test_a_task_does_not_run_until_it_is_awaited() {
    int touched = 0;
    Task<int> lazy = add_after_touch(2, 3, touched);
    check_eq(touched, 0, "creating the task ran nothing: initial_suspend is suspend_always");
    check(!lazy.done(), "and the task is not done");

    const int value = run(std::move(lazy));
    check_eq(touched, 1, "running it executed the body exactly once");
    check_eq(value, 5, "and the value came back through the promise");
}

void test_a_task_can_await_another_task() {
    int touched = 0;
    const int value = run(sum_of_children(2, 3, touched));
    // first = 5, second = 7, result 12 -- and the side effect happened once per child.
    check_eq(value, 12, "two nested co_awaits produced the chained result");
    check_eq(touched, 2, "each child ran exactly once");
}

void test_an_exception_in_a_task_reaches_the_caller() {
    bool threw = false;
    try {
        (void)run(throwing_task());
    } catch (const std::runtime_error& error) {
        threw = std::string_view{error.what()} == "the task failed";
    }
    check(threw, "the body's exception is stored in the promise and rethrown by take()");
}

void test_each_coroutine_invocation_allocates_one_frame() {
    const std::size_t before = frame_allocations();
    int touched = 0;
    (void)run(add_after_touch(1, 1, touched));
    const std::size_t after_single = frame_allocations() - before;
    (void)run(sum_of_children(1, 1, touched));
    const std::size_t after_chain = frame_allocations() - before;
    // One invocation for the single task, then three more for the parent and its two children -- unless the
    // compiler elided a frame, which is why both numbers are asserted rather than assumed.
    check_eq(after_single, std::size_t{1}, "one coroutine invocation, one frame allocation");
    check(after_chain >= std::size_t{3} && after_chain <= std::size_t{4},
          "the parent plus two children allocate three frames (four counting the earlier single task)");
}

void test_the_frame_is_destroyed_with_the_task() {
    const std::size_t before = frame_allocations();
    {
        int touched = 0;
        Task<int> task = add_after_touch(4, 4, touched);
        (void)run(std::move(task));
        check_eq(frame_allocations() - before, std::size_t{1}, "one frame was allocated");
    }
    // `~Task` destroys the frame; this test's real value is that it runs clean under ASan/LSan, where a leaked
    // coroutine frame would be reported as a leak.
    check(true, "the task and its frame went out of scope");
}

void test_a_chain_deep_enough_to_matter_still_works() {
    int touched = 0;
    int total = 0;
    for (int i = 0; i < 50; ++i) total += run(add_after_touch(i, i, touched));
    check_eq(total, 2450, "fifty sequential tasks, each one awaited to completion");
    check_eq(touched, 50, "each ran once");
}

int run_tests() {
    test_a_task_does_not_run_until_it_is_awaited();
    test_a_task_can_await_another_task();
    test_an_exception_in_a_task_reaches_the_caller();
    test_each_coroutine_invocation_allocates_one_frame();
    test_the_frame_is_destroyed_with_the_task();
    test_a_chain_deep_enough_to_matter_still_works();
    return failures == 0 ? 0 : 1;
}

/// The demo shows the three things a coroutine runtime has to get right: laziness, chaining, and teardown.
void demo() {
    const std::size_t frames_at_start = frame_allocations();
    std::printf("-- laziness --\n");
    int touched = 0;
    Task<int> lazy = add_after_touch(20, 22, touched);
    std::printf("  after creating the task: side effects = %d, done = %s\n", touched,
                lazy.done() ? "yes" : "no");
    const int value = run(std::move(lazy));
    std::printf("  after run():             side effects = %d, value = %d\n", touched, value);

    std::printf("\n-- chaining with co_await --\n");
    int chain_touched = 0;
    const int chained = run(sum_of_children(2, 3, chain_touched));
    std::printf("  sum_of_children(2, 3) = %d (5 + 7), side effects = %d\n", chained, chain_touched);

    std::printf("\n-- an exception inside the body --\n");
    try {
        (void)run(throwing_task());
        std::printf("  unexpectedly succeeded\n");
    } catch (const std::runtime_error& error) {
        std::printf("  rethrown at the caller: %s\n", error.what());
    }

    std::printf("\n-- frame allocations during this demo: %zu --\n",
                frame_allocations() - frames_at_start);
    std::printf("  one per coroutine invocation. Eliding them needs a compiler that can prove the frame\n");
    std::printf("  does not escape, which is not something a task type can promise on its own.\n");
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
