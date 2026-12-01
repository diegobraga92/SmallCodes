/// @file
/// Sanitizer debugging, made runnable: three deliberate defects, the tool that catches each one, and a
/// harness that proves the tool reports it without ever crashing the test binary itself.
///
/// * **A sanitizer is a compiler flag plus a runtime, and the flag is the part people forget.** ASan and
///   TSan are mutually exclusive (both want the allocator), UBSan composes with either, and none of them
///   are on by default. The three `kHas*` constants below read what the compilers actually expose —
///   `__SANITIZE_ADDRESS__` and `__SANITIZE_THREAD__` on GCC, `__has_feature` on Clang, and for UBSan on
///   GCC, which defines no macro at all, the `LADDER_SANITIZE` define the CMake option adds. Detecting
///   the tool you are debugging with is step zero, and it is genuinely awkward.
/// * **The crashing code cannot run in the test process.** A CTest entry that dies of SIGABRT is a red
///   test, not a proof, and `WILL_FAIL` does not invert a signal. So `--selftest` re-executes *itself*
///   as a child (`popen("./binary --victim=use-after-free 2>&1")`), reads the child's report from the
///   pipe, and asserts on the text. The parent never touches the defect.
/// * **Each defect belongs to exactly one tool.** A dangling read is ASan's (it owns the redzone), signed
///   overflow is UBSan's (it is not a memory error at all), and an unsynchronised increment is TSan's
///   (ASan sees nothing because both threads write to live memory). Choosing the wrong tool is the
///   classic wasted afternoon: the build is green, the bug is real.
/// * **UBSan recovers by default; ASan does not.** `-fsanitize=undefined` prints `runtime error: signed
///   integer overflow` and *carries on*, so the assertion has to be on the report rather than on the exit
///   status. ASan aborts the process. A harness that checks only `exit != 0` therefore passes for one tool
///   and fails for the other, which is why the tests check the marker in the output.
/// * **Without the sanitizer, the victim declines to misbehave.** In a clean build the same function
///   prints what it *would* have done and returns success. That is what keeps `ctest` honest: the defect
///   lives in the source, the crash lives in the child, and the explanation lives in every build.
/// * **The deliverable is the table.** Symptom -> tool -> flag -> what the report looks like. Debugging
///   starts by asking "which of these four do I have?", and `kDiagnoses` is that question answered in a
///   form a test can check (`tool_for("signed-overflow") == "UBSan"`).
/// * **Reproducing is the second half of the fix.** Every report below names a line of this file and a
///   command; the ASan one also names the allocation and the free, in that order, which is exactly the
///   pair a leak or a lifetime bug is made of.

#include <cstdio>
#include <cstdint>
#include <limits>
#include <string>
#include <string_view>
#include <thread>

namespace ladder {

// ---------------------------------------------------------------------------
// Which sanitizers did this translation unit get compiled with?
//
// GCC defines __SANITIZE_ADDRESS__ and __SANITIZE_THREAD__, but *not* __SANITIZE_UNDEFINED__; Clang
// defines none of those and offers __has_feature instead. So the build also signals the one the
// preprocessor cannot see: CMake's -DLADDER_SANITIZE=ON adds -DLADDER_SANITIZE=1, and that is the
// honest way to answer "is UBSan on?" on GCC.
// ---------------------------------------------------------------------------
#if defined(__has_feature)
#define LADDER_HAS_FEATURE(x) __has_feature(x)
#else
#define LADDER_HAS_FEATURE(x) 0
#endif

#if defined(__SANITIZE_ADDRESS__) || LADDER_HAS_FEATURE(address_sanitizer) || defined(LADDER_SANITIZE)
constexpr bool kHasAddressSanitizer = true;
#else
constexpr bool kHasAddressSanitizer = false;
#endif

#if defined(__SANITIZE_UNDEFINED__) || LADDER_HAS_FEATURE(undefined_behavior_sanitizer) || \
    defined(LADDER_SANITIZE)
constexpr bool kHasUndefinedBehaviorSanitizer = true;
#else
constexpr bool kHasUndefinedBehaviorSanitizer = false;
#endif

#if defined(__SANITIZE_THREAD__) || LADDER_HAS_FEATURE(thread_sanitizer)
constexpr bool kHasThreadSanitizer = true;
#else
constexpr bool kHasThreadSanitizer = false;
#endif

#undef LADDER_HAS_FEATURE

/// One row of the table this item exists to teach: the defect, the tool that sees it, and the flag.
struct Diagnosis {
    std::string_view victim;
    std::string_view tool;
    std::string_view flag;
    std::string_view symptom;
};

inline constexpr Diagnosis kDiagnoses[] = {
    {"use-after-free", "ASan", "-fsanitize=address",
     "heap-use-after-free, with the allocation and the free in the report"},
    {"signed-overflow", "UBSan", "-fsanitize=undefined",
     "runtime error: signed integer overflow, and execution continues"},
    {"data-race", "TSan", "-fsanitize=thread",
     "WARNING: ThreadSanitizer: data race, with both stacks"},
};

[[nodiscard]] constexpr std::string_view tool_for(std::string_view victim) noexcept {
    for (const Diagnosis& row : kDiagnoses) {
        if (row.victim == victim) return row.tool;
    }
    return "unknown";
}

}  // namespace ladder

// ---------------------------------------------------------------------------
// The three victims. Each one is a single, minimal defect, and each one refuses to
// run unless the sanitizer that can see it was compiled in.
// ---------------------------------------------------------------------------
namespace {

using ladder::kHasAddressSanitizer;
using ladder::kHasThreadSanitizer;
using ladder::kHasUndefinedBehaviorSanitizer;
using ladder::tool_for;

/// A read through a pointer whose buffer has been freed. ASan's redzone follows the memory, so the read
/// is reported the moment it happens -- with the allocation stack and the free stack.
int victim_use_after_free() {
    if (!kHasAddressSanitizer) {
        std::printf("no ASan in this build: the read below would be a heap-use-after-free\n");
        return 0;
    }
    int* block = new int[4]{1, 2, 3, 4};
    delete[] block;
    std::printf("reading block[0] after delete[] -- ASan should abort here\n");
    std::fflush(stdout);
    return block[0];
}

/// Signed overflow: not a memory error, invisible to ASan, and *recoverable* under UBSan -- the report is
/// printed and the program keeps running, which is why the harness checks the text.
int victim_signed_overflow() {
    if (!kHasUndefinedBehaviorSanitizer) {
        std::printf("no UBSan in this build: INT_MAX * 2 would wrap, which is undefined behaviour\n");
        return 0;
    }
    const int value = std::numeric_limits<int>::max();
    std::printf("computing %d * 2 -- UBSan should print a runtime error and continue\n", value);
    std::fflush(stdout);
    // `volatile` is here so the compiler cannot fold the expression at compile time and emit
    // -Woverflow; the multiply still happens at run time, which is where UBSan watches it.
    volatile int lhs = value;
    const int doubled = lhs * 2;
    return doubled == 0 ? 1 : 0;
}

/// A data race on a live `int`: both threads write to memory that is alive, so ASan has nothing to say
/// and only TSan (or a bad day) notices.
int victim_data_race() {
    if (!kHasThreadSanitizer) {
        std::printf("no TSan in this build: the unsynchronised increments below are a data race\n");
        return 0;
    }
    int shared = 0;
    const auto bump = [&shared] {
        for (int i = 0; i < 10000; ++i) ++shared;
    };
    std::thread first(bump);
    std::thread second(bump);
    first.join();
    second.join();
    std::printf("two threads incremented one int: %d\n", shared);
    return 0;
}

}  // namespace

/// Dispatch used by the child process. `--victim=none` (or anything unknown) is a no-op, so a typo in the
/// harness fails an assertion instead of crashing a build.
int run_victim(std::string_view name) {
    if (name == "use-after-free") return victim_use_after_free();
    if (name == "signed-overflow") return victim_signed_overflow();
    if (name == "data-race") return victim_data_race();
    std::printf("unknown victim: %.*s\n", static_cast<int>(name.size()), name.data());
    return 2;
}

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

#include <sys/wait.h>

int failures = 0;

/// `argv[0]`, so the harness can re-execute *this* binary. Set by `main` before the tests run.
std::string self_path;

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

/// What a child run produced: whether it started, its wait status, and everything it said on stdout and
/// stderr (the command redirects `2>&1`, so the sanitizer report arrives in the same pipe).
struct ChildRun {
    bool ran = false;
    int status = 0;
    std::string output;

    [[nodiscard]] bool reported(std::string_view marker) const {
        return output.find(marker) != std::string::npos;
    }
    [[nodiscard]] bool died_of_a_signal() const { return WIFSIGNALED(status); }
};

/// Runs `self --victim=<name>` in a child process and captures its combined output. This is the whole
/// trick: the defect crashes a process that is not the test process, so `ctest` stays green while the
/// sanitizer report is asserted on.
ChildRun run_victim_in_child(std::string_view victim) {
    ChildRun run;
    // Quotes matter: the build directory for this item contains a space ("037 --- sanitizer_debugging").
    const std::string command = "'" + self_path + "' --victim=" + std::string(victim) + " 2>&1";
    std::FILE* pipe = ::popen(command.c_str(), "r");
    if (pipe == nullptr) return run;

    char buffer[512];
    while (std::fgets(buffer, sizeof buffer, pipe) != nullptr) run.output += buffer;
    run.status = ::pclose(pipe);
    run.ran = true;
    return run;
}

void test_the_table_names_the_tool_that_owns_each_defect() {
    check_eq(tool_for("use-after-free"), std::string_view{"ASan"}, "a dangling read belongs to ASan");
    check_eq(tool_for("signed-overflow"), std::string_view{"UBSan"},
             "signed overflow is a UB report, not a memory error");
    check_eq(tool_for("data-race"), std::string_view{"TSan"},
             "a race on live memory is invisible to ASan");
    check_eq(tool_for("heap-buffer-overflow"), std::string_view{"unknown"},
             "and an unknown symptom does not get a confident answer");
}

void test_use_after_free_is_caught_by_address_sanitizer() {
    const ChildRun child = run_victim_in_child("use-after-free");
    check(child.ran, "the child process started");
    check(!child.output.empty(), "and said something the parent could read");

    if (kHasAddressSanitizer) {
        check(child.reported("AddressSanitizer"), "ASan names itself in the report");
        check(child.reported("heap-use-after-free"), "and names the defect");
        check(child.status != 0, "and the child does not exit cleanly");
    } else {
        check_eq(child.status, 0, "without ASan the victim declines to misbehave");
        check_eq(child.died_of_a_signal(), false, "so the run is not a crash");
        check(child.reported("no ASan in this build"), "and it says which build this is");
    }
}

void test_signed_overflow_is_caught_by_undefined_behaviour_sanitizer() {
    const ChildRun child = run_victim_in_child("signed-overflow");
    check(child.ran, "the child process started");

    if (kHasUndefinedBehaviorSanitizer) {
        check(child.reported("runtime error"), "UBSan prints a runtime error");
        check(child.reported("signed integer overflow"), "naming the operation");
        // UBSan recovers by default: the process keeps going, which is exactly why the harness has to
        // assert on the text and not on the exit status.
        check_eq(child.status, 0, "and the child still exits 0: recovering is the default");
    } else {
        check_eq(child.status, 0, "without UBSan the victim declines to misbehave");
        check(child.reported("no UBSan in this build"), "and says so");
    }
}

void test_data_race_is_caught_by_thread_sanitizer() {
    const ChildRun child = run_victim_in_child("data-race");
    check(child.ran, "the child process started");

    if (kHasThreadSanitizer) {
        check(child.reported("ThreadSanitizer"), "TSan names itself in the report");
        check(child.reported("data race"), "and names the defect");
    } else {
        check_eq(child.status, 0, "without TSan the victim declines to misbehave");
        check(child.reported("no TSan in this build"), "and says so");
    }
}

void test_an_unknown_victim_is_reported_rather_than_executed() {
    const ChildRun child = run_victim_in_child("heap-buffer-overflow");
    check(child.ran, "the child process started");
    check(child.reported("unknown victim"), "a name outside the table is refused");
    check(!child.died_of_a_signal(), "and refused without crashing");
    check_eq(WEXITSTATUS(child.status), 2, "with a status of its own");
}

int run_tests() {
    test_the_table_names_the_tool_that_owns_each_defect();
    test_use_after_free_is_caught_by_address_sanitizer();
    test_signed_overflow_is_caught_by_undefined_behaviour_sanitizer();
    test_data_race_is_caught_by_thread_sanitizer();
    test_an_unknown_victim_is_reported_rather_than_executed();
    return failures == 0 ? 0 : 1;
}

/// The demo prints the table and then what this build actually is -- which is the first question to ask
/// before blaming the code.
void demo() {
    std::printf("-- which tool owns which defect --\n");
    std::printf("  %-18s %-7s %-22s %s\n", "victim", "tool", "flag", "what the report says");
    for (const ladder::Diagnosis& row : ladder::kDiagnoses) {
        std::printf("  %-18.*s %-7.*s %-22.*s %.*s\n", static_cast<int>(row.victim.size()),
                    row.victim.data(), static_cast<int>(row.tool.size()), row.tool.data(),
                    static_cast<int>(row.flag.size()), row.flag.data(),
                    static_cast<int>(row.symptom.size()), row.symptom.data());
    }

    std::printf("\n-- and what this build is --\n");
    std::printf("  ASan  : %s\n", kHasAddressSanitizer ? "on" : "off (no __SANITIZE_ADDRESS__)");
    std::printf("  UBSan : %s\n",
                kHasUndefinedBehaviorSanitizer ? "on" : "off (no __SANITIZE_UNDEFINED__)");
    std::printf("  TSan  : %s\n", kHasThreadSanitizer ? "on" : "off (no __SANITIZE_THREAD__)");

    std::printf("\n-- run a victim on demand --\n");
    std::printf("  %s --victim=use-after-free    (crashes only when ASan is compiled in)\n",
                self_path.c_str());
    std::printf("  %s --victim=signed-overflow   (a report, and execution continues)\n", self_path.c_str());
    std::printf("  %s --victim=data-race         (needs -fsanitize=thread)\n", self_path.c_str());
    std::printf("\n-- reproduce this build's reports --\n");
    std::printf("  cmake -S cpp/practices -B build-asan -DLADDER_SANITIZE=ON\n");
    std::printf("  cmake --build build-asan && ctest --test-dir build-asan\n");
}

}  // namespace

int main(int argc, char** argv) {
    const std::string_view first = argc > 1 ? std::string_view(argv[1]) : std::string_view{};

    if (first.starts_with("--victim=")) {
        return run_victim(first.substr(std::string_view{"--victim="}.size()));
    }

    self_path = argv[0];
    const bool selftest = first == "--selftest";
    const int status = run_tests();
    if (selftest) {
        std::printf("%s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
        return status;
    }
    demo();
    return status;
}
