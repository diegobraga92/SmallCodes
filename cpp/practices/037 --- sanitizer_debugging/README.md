# 037 · Sanitizer debugging

Three deliberate defects and the tool that owns each one — runnable, because `--selftest` re-executes
*itself* as a child and asserts on that child's sanitizer report. ASan for the dangling read, UBSan for the
signed overflow, TSan for the data race, and a clean build that explains what it would have done instead of
crashing.

## Problem

- The binary contains three minimal defects behind an explicit flag:
  `--victim=use-after-free`, `--victim=signed-overflow`, `--victim=data-race`.
- `--selftest` never runs a defect in the test process. It spawns a child
  (`popen("'<self>' --victim=<name> 2>&1")`), captures the combined output, and asserts on the report. A
  crashing child is a passing test; a crashing *test binary* would be a red build with no information.
- Each victim refuses to misbehave unless the sanitizer that can see it was compiled in. In a clean build
  it prints the explanation and returns 0, which is what keeps `ctest` green in the default configuration.
- `kDiagnoses` is the deliverable table: symptom → tool → flag → what the report looks like, queryable with
  `tool_for("signed-overflow") == "UBSan"`.
- Detection is real rather than assumed: `__SANITIZE_ADDRESS__` / `__SANITIZE_THREAD__` on GCC,
  `__has_feature(...)` on Clang, and — because GCC exposes no UBSan macro at all — the `LADDER_SANITIZE`
  define that `-DLADDER_SANITIZE=ON` adds.

## Interface

```cpp
constexpr bool kHasAddressSanitizer;            // ASan
constexpr bool kHasUndefinedBehaviorSanitizer;  // UBSan
constexpr bool kHasThreadSanitizer;             // TSan

struct Diagnosis {
    std::string_view victim;    // "use-after-free"
    std::string_view tool;      // "ASan"
    std::string_view flag;      // "-fsanitize=address"
    std::string_view symptom;   // what the report says
};
inline constexpr Diagnosis kDiagnoses[3];
[[nodiscard]] constexpr std::string_view tool_for(std::string_view victim) noexcept;

int run_victim(std::string_view name);          // the child's entry point, after `--victim=`
```

## Why this design

1. **The crash has to happen in another process.** A sanitizer's whole job is to abort (ASan) or to print
   from a corrupt state (TSan); a test that asserts on its own death cannot then assert on anything else.
   Re-executing with `--victim=` gives the parent a corpse to examine and a report to read. This is the one
   design decision that makes the item testable at all.
2. **A pipe, not a temporary file.** `popen("… 2>&1")` merges stderr into the stream the parent reads, so
   the report arrives in order with the victim's own `printf`s and there is nothing to clean up. The quoted
   path matters: this binary's directory contains a space (`037 --- sanitizer_debugging`), and an unquoted
   `popen` would split it.
3. **The guard makes the clean build honest.** `if (!kHasAddressSanitizer) { explain; return 0; }` means the
   default build executes no undefined behaviour, so "ASan-clean" stays meaningful for the other items. The
   defect still exists in the source — that is the point of the item — but it only runs where something is
   watching.
4. **Assert on the text, not on the exit status.** UBSan recovers by default: `runtime error: signed integer
   overflow` is printed and the process carries on with a wrapped value, exit code 0. A harness that only
   checks `status != 0` passes for ASan and silently fails to notice UBSan. Both branches of each test check
   the marker they expect.
5. **One defect per tool, chosen to be invisible to the others.** A dangling read is ASan's (it owns the
   redzone around freed memory); signed overflow has no memory involved at all, so ASan sees nothing; a race
   on a live `int` has no invalid access, so ASan still sees nothing and only TSan's happens-before tracking
   reports it. The table is where that separation is written down.
6. **Detecting the tool is genuinely awkward on GCC.** `-fsanitize=undefined` defines no macro — verified,
   not assumed — so a build that "just works" with ASan can silently skip the UBSan path. The
   `LADDER_SANITIZE` define is the fix, wired in the umbrella `CMakeLists.txt` next to the flags it
   describes so the two cannot drift.
7. **The failure mode without the tool is documented, not silent.** Every victim prints `no ASan in this
   build: the read below would be a heap-use-after-free`. Someone running the default binary sees a correct
   explanation rather than a mystery success.

## Complexity

| operation | cost |
|---|---|
| `run_victim` | O(1) dispatch, one `printf` per victim |
| `tool_for` | O(3) — a linear scan of a three-row table |
| `--selftest` | five child processes (three victims plus two negative cases), each milliseconds |
| ASan victim | one `new[]`/`delete[]` pair and one read; the report itself is ~20 lines |
| TSan victim | two threads, 10 000 increments each — enough for TSan to see the race, small enough to be instant |

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Running the victim in the test process | CTest records SIGABRT, `WILL_FAIL` does not invert a signal, and the report is lost | `test_use_after_free_is_caught_by_address_sanitizer` (the parent survives; the child does not) |
| Asserting on the exit status only | UBSan recovers, so the "failure" looks like success | `test_signed_overflow_is_caught_by_undefined_behaviour_sanitizer` (`status == 0` *and* the report present) |
| Assuming `__SANITIZE_UNDEFINED__` exists | the UBSan branch never runs on GCC | the `kHas*` constants, plus `demo()` printing which ones are on |
| Choosing ASan for a data race | a green build and a real race: both writes touch live memory | `test_the_table_names_the_tool_that_owns_each_defect` (`tool_for("data-race") == "TSan"`) |
| An unquoted path in `popen` | the command splits at the space in the directory name and the child never starts | `check(child.ran, "the child process started")` |
| A typo in `--victim=` | an unrelated crash, or a silent pass | `test_an_unknown_victim_is_reported_rather_than_executed` (exit status 2, `unknown victim`) |

## Drills

**D14 · Cache, false sharing, branches.** The drill is about seeing what the machine actually does; a
sanitizer is the same idea one layer up, at the level of memory lifetime and synchronisation. Exercise: take
the two-counter false-sharing example from the drill, run it under TSan, and confirm TSan reports the *data
race* (two threads, no happens-before) even when the timing happens to be fine — then add the `alignas(64)`
padding the drill asks for and confirm TSan's report does not change, because padding fixes cache-line
contention, not synchronisation. That distinction is this item's point.

**P05 · Property-based tests and a fuzzer.** The drill's invariant loop is what the sanitizers make *total*:
a fuzz corpus is only useful if a crash is reproducible, and `ASAN_OPTIONS=abort_on_error=1` plus UBSan's
`-fno-sanitize-recover=all` is what turns "sometimes prints a warning" into a failing run. Exercise: rebuild
with `-DLADDER_SANITIZE=ON -DCMAKE_CXX_FLAGS=-fno-sanitize-recover=all` and change the UBSan test's
expectation from `status == 0` to `status != 0` — one line moves, which is what a well-factored harness buys.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The three defects are
textbook shapes (a read after `delete[]`, `INT_MAX * 2`, two unsynchronised `++`), chosen because each is
caught by exactly one of the three tools. Written for this item: the re-exec harness, the compile-time tool
detection including the GCC/UBSan gap, the `Diagnosis` table, and the build-aware assertions that pass both
in the clean build and in the `-DLADDER_SANITIZE=ON` build.

Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).
