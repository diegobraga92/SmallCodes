# Refreshers Theory Drills — Time-Boxed Exercises

Time-boxed, hands-on drills that map **one-to-one onto every chapter** of
[`../Refreshers/`](../Refreshers). Where [`exercises.md`](exercises.md) answers
"what would a senior interviewer ask?", this file answers "how do I *fixate* the
theory?" — each chapter gets at least one drill, and each drill fits a block you
can actually find in a day.

**Relationship to the other docs**

| Need | Go to |
|------|-------|
| Interview-shaped problems, priorities, API sketches | [`exercises.md`](exercises.md) |
| 30-day sequence | [`practice_plan.md`](practice_plan.md) |
| Pass/fail checklist | [`readiness_scorecard.md`](readiness_scorecard.md) |
| Fixate one theory chapter in 15–90 minutes | this file |

Everything here is C++ and standard-library only; platform chapters (POSIX, Win32,
MFC) say so explicitly.

## How to practise — the fixation ladder

Run every drill in the same five steps. The point is **recall before reference**:
if you open the Refreshers file first, you are reading, not fixating.

| Step | Budget | What you do |
|------|--------|-------------|
| 1. Recall | first 5 min | Write the API, the rules, or the answer from memory. No editor autocomplete on semantics. |
| 2. Build | bulk of the block | Write the code the drill asks for. Compile with `-Wall -Wextra -Wpedantic`. |
| 3. Break | last 5 min | Deliberately trigger the failure the chapter warns about (UB, dangling view, race, ODR clash, layout break). Keep the diagnostic. |
| 4. Explain | 5 min, out loud | Semantics, complexity, guarantee, tradeoff — as if asked in a review. |
| 5. Productionise | 2 min note | One line: what would change in real code, and what you would monitor. |

Rules of the ladder:

- **Close `../Refreshers` first**, then diff against it at the end. Differences are
  the actual study material.
- Every drill ends in **something that runs** — a `main` with assertions or a test.
- "Break" steps that would corrupt memory go behind a sanitizer build and a comment.
- One line per drill in a log file: date, drill ID, what surprised you, re-run date.
- Re-run the same drill **unaided at D+2 and D+7**. Fixation is spacing, not volume.

## Coverage matrix

`Status` is relative to the pre-existing catalogue: `covered` = [`exercises.md`](exercises.md)
already exercises it; `drill` = this file adds it; `P3 optional` = deliberately deferred.

### Chapters 00–17

| Chapter | Topic | Drill(s) | Status |
|---------|-------|----------|--------|
| `00_basic_types.cpp` | integers, floats, chars, bool, `auto`/`decltype`, enums, sizes, sign, endianness | W01, W02, S01 | drill (was uncovered) |
| `01_conditionals_and_loops.cpp` | if/switch, init-statements, loops, range-for, `goto` | W03 | drill (was uncovered) |
| `02_storage_and_operators.cpp` | storage classes, operators, const correctness, casting, `constexpr` | W04, W05, W06, S10 | drill (was partial) |
| `03_functions.cpp` | overloads, default args, lambdas/IIFE, `constexpr` functions, fn pointers | W07, W08, S03, D06 | drill (was uncovered) |
| `04_pointer_basics.cpp` | pointers, references, `nullptr`, arithmetic, stack/heap, `new`/`delete`, alignment | W09, W10 | drill + covered (RAII wrapper) |
| `05_compilation.cpp` | preprocessor, translation units, ODR, linkage, headers | W11, D03 | drill (was uncovered) |
| `06_includes_and_namespaces.cpp` | include guards, circular deps, namespaces, ADL | W12 | drill (was uncovered) |
| `07_value_categories.cpp` | lvalue/prvalue/xvalue, materialisation, elision | S08, D02 | covered (B: move semantics) |
| `08_containers.cpp` | STL containers, iterators, algorithms, `string`/`string_view` | S04, S05, S06, D01 | covered (LRU, TTL) + drill |
| `09_move_and_copyelision.cpp` | Rule of Five, forwarding, RVO/NRVO | S08, D01, D02 | covered |
| `10_modern_cpp.cpp` | structured bindings, modules, coroutines, `<=>` | W13, P01 | drill (was partial) |
| `11_templates.cpp` | function/class templates, specialisation, variadics, SFINAE, CRTP | D07, D08 | covered (B) + drill |
| `12_modern_utilities.cpp` | `optional`, `variant`, `function`, `bind`, `static_assert`, `using` | W14, S02, S11 | drill (was partial) |
| `13_smart_pointers.cpp` | unique/shared/weak, custom deleters, cycles | existing B rows, S08 | covered |
| `14_threads.cpp` | thread lifecycle, mutex, condition variables, atomics, deadlock | existing A rows, X08 | covered |
| `15_async.cpp` | `async`, `future`, `promise`, `packaged_task`, `shared_future` | X09 | drill (was partial) |
| `16_classes.cpp` | ctors/dtors, Rule of Five, `this`, inheritance, polymorphism, RAII | S09, D09 | drill (was partial) |
| `17_advanced_oop.cpp` | diamond inheritance, friends, nested classes, CRTP, type erasure, PIMPL, NVI | D08, D09 | covered (plugin) + drill |

### Chapters 18–34 and extras

| Chapter | Topic | Drill(s) | Status |
|---------|-------|----------|--------|
| `18_solid.cpp` | SRP, OCP, LSP, ISP, DIP | D10, existing B | covered |
| `19_posix_apis.cpp` | process info, filesystem, low-level I/O, time, env, `sysconf` | X01, X03, X10 | drill (was uncovered) |
| `20_windows_apis.cpp` | Win32, registry, services, virtual memory | X10, P04 | drill — P3 unless the target is Windows |
| `21_system_calls.cpp` | `fork`/`exec`, file descriptors, `mmap`, signals | X02, X03, X04 | drill (was uncovered) |
| `22_network_ipc.cpp` | TCP/UDP sockets, pipes, shared memory, queues, semaphores | X05, X06 | covered (TCP framing) + drill |
| `23_advanced_templates.cpp` | expression templates, lazy evaluation | D13 | drill (was uncovered) |
| `24_exceptions.cpp` | exception types, unwinding, guarantees, when not to throw | S07, S12 | covered (safe division) + drill |
| `25_testing.cpp` | unit, mock, property-based, fuzz, integration, perf, MT tests | D11, P05 | drill (was partial) |
| `26_design_patterns.cpp` | 17 GoF patterns | D08, existing A | covered (2 of 17) + drill |
| `27_perf_optimization.cpp` | API/ABI versioning, style, secure coding, DI, testability, refactoring | D04, D10 | drill (was tangential) |
| `28_ffi_and_good_practices.cpp` | ABI, C ABI, header-only vs compiled, versioning, linkers, FFI | D09, D12, X07 | drill (was uncovered) |
| `29_low_level.cpp` | branch prediction, caches, false sharing, ordering, allocators | D14, P02 | drill (was partial) |
| `30_build_systems_cmake.cpp` | CMake, build types, sanitizers, LTO, packages, cross-compile | D03, D04, P03 | drill (was uncovered) |
| `31_advanced_concurrency.cpp` | atomics, memory ordering, lock-free structures, thread pools, `jthread` | existing A rows, X08 | covered |
| `32_ranges_views.cpp` | ranges, views, pipelines, projections, constraints | D05 | drill (was uncovered) |
| `33_allocators_memory.cpp` | allocator interface, pool/arena, PMR, alignment | existing A row, P02 | covered |
| `34_type_traits_metaprogramming.cpp` | traits, SFINAE, `constexpr`, concepts, TMP | W14, D06, D07 | covered (partial) + drill |
| `MFC/` | Win32/MFC GUI stack (21 files) | P04 | P3 optional |
| `_cpp_review.cpp` | ownership/concurrency/perf question bank | S08, D01, X08 | covered (README §6a–6c) |

**Coverage check:** 35 numbered chapters + `MFC/` + `_cpp_review.cpp` = 37 entries,
37 rows above. No chapter is left without an exercise.

## Block overview

| Block | Length | Count | Total | Purpose |
|-------|--------|-------|-------|---------|
| **W** warm-up | 15 min | 14 | 3.5 h | One rule, one snippet, one `static_assert` — semantic recall. |
| **S** standard | 30 min | 12 | 6 h | One utility built and tested end-to-end. |
| **D** deep | 45–60 min | 14 | ~13 h | Two chapters combined into a small, real artefact. |
| **X** systems | 60–90 min | 10 | ~12 h | OS/network/ABI work you can only learn by running it. |
| **P** peripheral | 90+ min | 5 | ~7.5 h | Specialised topics; P2/P3, do after the rest. |

Full coverage ≈ **40 focused hours**. The [`20-hour route`](#20-hour-route-p0p1-only)
below covers the highest-signal half.

## W — Warm-up blocks (15 minutes)

### W01 · Type sizes, ranges, endianness, overflow
*[`00_basic_types.cpp`](../Refreshers/00_basic_types.cpp) · 15 min*

- **Build:** a `main` that `static_assert`s `sizeof` and `std::numeric_limits`
  boundaries for every fundamental type plus `int8_t`…`int64_t`; prints the machine's
  endianness by `std::memcpy`-ing `0x12345678` into `unsigned char[4]`; implements
  `uint32_t wrap_add(uint32_t, uint32_t)`.
- **Break:** signed `int` overflow and unsigned wraparound under
  `-fsanitize=undefined`; `int x{3.14}` (compile error) versus `int x(3.14)`.
- **Explain:** why `char` is one byte *by definition*, why signed overflow is UB but
  unsigned wraps, which of these sizes are platform-dependent.
- **Done when:** four `static_assert`s pass and you can narrate the UBSan report.

### W02 · `enum class`, underlying types, bit flags
*[`00_basic_types.cpp`](../Refreshers/00_basic_types.cpp) · 15 min*

- **Build:** `enum class Permission : std::uint8_t` with `constexpr` `operator|`, `&`,
  `has_flag(p, f)` and a `to_string` over a constexpr array; print `sizeof` for both a
  scoped and an unscoped enum.
- **Break:** implicit conversion from an unscoped enum to `int`; comparing two different
  `enum class` values (compile error) — record the message.
- **Explain:** scoping, underlying-type control, why the implicit conversion is banned,
  how helper operators keep flags type-safe.
- **Done when:** a permission set prints `READ|WRITE` and only `READ|WRITE`.

### W03 · Control flow, and turning `goto` into structure
*[`01_conditionals_and_loops.cpp`](../Refreshers/01_conditionals_and_loops.cpp) · 15 min*

- **Build:** `days_in_month(year, month)` as a `switch` with a C++17 init-statement;
  the same triple-nested-loop break written three ways (`goto`, flag, lambda with
  `return`); a `do { } while` input-validation loop.
- **Break:** reproduce the `val & 1 == 0` precedence bug, then fix it with parentheses;
  `goto` jumping over an initialisation (compile error).
- **Explain:** `switch` fall-through, why init-statement scope is tighter, why the
  lambda form reads better than the flag.
- **Done when:** the precedence bug is shown broken *and* fixed in the same file.

### W04 · Const correctness
*[`02_storage_and_operators.cpp`](../Refreshers/02_storage_and_operators.cpp) · 15 min*

- **Build:** a small class with both `operator[]` overloads (const and non-const),
  a `const` method that updates a `mutable` hit-counter, and a `constexpr` constructor
  used to make a `constexpr` object.
- **Break:** call a non-const member on a `const` object; `const_cast` the constness off
  a genuinely `const` object and show the optimiser disagreeing with you.
- **Explain:** logical versus bitwise constness; the two legitimate uses of `mutable`
  (caching, `std::mutex`); why `const` is a thread-safety *prerequisite*.
- **Done when:** the two overloads are proven to be selected by constness (print a tag).

### W05 · Storage classes and linkage across two translation units
*[`02_storage_and_operators.cpp`](../Refreshers/02_storage_and_operators.cpp) · 15 min*

- **Build:** `lib.cpp` + `main.cpp` with one `extern` global, one `static` global, one
  anonymous-namespace function, one `inline` variable (C++17), one `thread_local`
  counter; build both together with `-std=c++20`.
- **Break:** define the same non-`inline` global in both TUs (multiple definition); move
  a `static` object to external linkage and watch the clash; inspect both with
  `nm -C lib.o main.o`.
- **Explain:** internal vs external linkage, the ODR, why `inline` variables exist.
- **Done when:** `nm` output shows lower-case `t`/`d` for the internal symbols and
  upper-case `T`/`D` for the external ones.

### W06 · The cast taxonomy
*[`02_storage_and_operators.cpp`](../Refreshers/02_storage_and_operators.cpp) · 15 min*

- **Build:** `checked_narrow<T>(long long)` using `static_cast` plus a range test
  returning `std::optional<T>`; a polymorphic base/derived pair with `dynamic_cast` to
  both pointer and reference; `std::bit_cast<float>(uint32_t)`; one commented
  `const_cast` shim for a legacy `char*` API.
- **Break:** unchecked `static_cast` downcast to the wrong type (silent UB), then the same
  with `dynamic_cast` returning `nullptr` — contrast the outcomes.
- **Explain:** which cast can fail at runtime and how failure is reported; why
  `reinterpret_cast` is not a type-punning tool in C++20.
- **Done when:** a comment table lists all five casts with a "checked when?" column.

### W07 · Overload resolution
*[`03_functions.cpp`](../Refreshers/03_functions.cpp) · 15 min*

- **Build:** the overload set `f(int)`, `f(double)`, `f(const std::string&)`,
  `f(std::string&&)`, template `f(T)`; eight call sites, each with a comment predicting
  the winner (exact match → promotion → conversion → template).
- **Break:** force an ambiguity with `f(int)` + `f(double)` called on a `float`, then
  resolve it by adding `f(float)`; add `f(int, int = 0)` next to `f(int)` and explain why
  that is a hazard.
- **Explain:** the ranking rules, rvalue-reference versus const-reference binding,
  non-template versus template preference.
- **Done when:** all eight predictions were written *before* compiling and all eight were
  right.

### W08 · Default arguments vs `std::optional`
*[`03_functions.cpp`](../Refreshers/03_functions.cpp) · 15 min*

- **Build:** `connect(host, port = 5432, timeout = 1000ms)` and a second form
  `connect(host, Config)` where `Config` holds `std::optional` fields; call both forms
  from one call site.
- **Break:** skip a middle default (compile error); provoke an ambiguity by combining
  defaults with an overload.
- **Explain:** when defaults obstruct API evolution (you cannot change or reorder them),
  when an options struct is the better signature.
- **Done when:** you have written down which shape you would ship, and why.

### W09 · Pointers, references, constness, `nullptr`
*[`04_pointer_basics.cpp`](../Refreshers/04_pointer_basics.cpp) · 15 min*

- **Build:** `const int*`, `int* const`, `const int* const` on three lines with a comment
  each; an overload pair `f(int)` / `f(int*)` called with `0`, `NULL` and `nullptr`;
  pointer arithmetic over an array; a `(ptr, size)` pass-through.
- **Break:** dereference `nullptr` under ASan/UBSan; subtract two pointers into different
  arrays and see UBSan complain.
- **Explain:** a reference-vs-pointer decision table (may it be null? must it be
  reseatable? is arithmetic meaningful?).
- **Done when:** each of the three pointer-constness lines is explained in one sentence.

### W10 · `new`/`delete` discipline
*[`04_pointer_basics.cpp`](../Refreshers/04_pointer_basics.cpp) · 15 min*

- **Build:** `new int` / `delete`, `new int[n]` / `delete[]`, `std::make_unique<int[]>(n)`,
  then an RAII wrapper that replaces all of the raw forms.
- **Break:** mismatched `delete` on a `new[]` allocation, and a double delete — both
  under ASan, keeping the exact diagnostics.
- **Explain:** why `malloc`/`free` skip constructors and destructors; why placement `new`
  plus an explicit destructor call is how allocators and `optional` work.
- **Done when:** three ASan diagnostics are captured and each is explained in a comment.

### W11 · Compilation model: preprocessor, TU, ODR, `inline`
*[`05_compilation.cpp`](../Refreshers/05_compilation.cpp) · 15 min*

- **Build:** a three-file project (`util.h`, `util.cpp`, `main.cpp`); save the `-E`
  output; a macro with a side-effecting argument expanded by hand next to the compiler's
  expansion; both an include guard and `#pragma once`.
- **Break:** define a non-`inline` function in a header included by two TUs (multiple
  definition), fix it with `inline`; then change a macro that alters a struct layout and
  `diff` the `-E` output.
- **Explain:** the four translation phases, why templates live in headers, what the linker
  actually resolves versus what the compiler resolved.
- **Done when:** the `-E` diff is kept and each phase is explained in one paragraph.

### W12 · Includes, namespaces, ADL
*[`06_includes_and_namespaces.cpp`](../Refreshers/06_includes_and_namespaces.cpp) · 15 min*

- **Build:** two namespaces each declaring `struct Widget`; an ADL-driven `operator<<`
  and a `swap` found without qualification; an anonymous namespace for internal linkage;
  inline namespaces `v1`/`v2` selected by one `using` alias.
- **Break:** create a circular include (`a.h` ↔ `b.h`) and break it with a forward
  declaration; demonstrate a name collision caused by `using namespace` inside a header.
- **Explain:** ADL's lookup rules, why `using namespace` is banned in headers, what a
  forward declaration does and does not let you do.
- **Done when:** an ASCII comment shows the include graph before and after the fix.

### W13 · Structured bindings and `<=>`
*[`10_modern_cpp.cpp`](../Refreshers/10_modern_cpp.cpp) · 15 min*

- **Build:** decompose a `std::pair`, a `std::tuple<int, std::string, double>` and a
  three-member struct — once by value, once by reference; add a defaulted
  `operator<=>` to the struct and `static_assert` all six comparisons; write a
  case-insensitive compare returning `std::weak_ordering`.
- **Break:** try to bind a struct with private members (record the error, then fix it
  with a member `tie`); mutate through a by-value binding and show the original is
  unchanged.
- **Explain:** when `strong`/`weak`/`partial_ordering` applies; why bindings are values
  unless you ask for references.
- **Done when:** six `static_assert`s on comparison results pass.

### W14 · `static_assert`, traits, detection idiom
*[`12_modern_utilities.cpp`](../Refreshers/12_modern_utilities.cpp) ·
[`34_type_traits_metaprogramming.cpp`](../Refreshers/34_type_traits_metaprogramming.cpp) ·
15 min*

- **Build:** your own `is_same_v`-equivalent; `static_assert` on
  `std::is_nothrow_move_constructible_v` and `std::is_trivially_copyable_v` for two
  types; a `has_size_v` detector built on `std::void_t`.
- **Break:** write an intentionally failing `static_assert` (leave it commented out) and
  record the compiler's message verbatim.
- **Explain:** why these checks belong at compile time rather than in a unit test, and
  what "not a complete type" errors usually mean.
- **Done when:** three assertions pass and one compile error is quoted in a comment.

## S — Standard blocks (30 minutes)

### S01 · Checked arithmetic utility
*[`00_basic_types.cpp`](../Refreshers/00_basic_types.cpp) · 30 min*

- **Build:** `std::optional<std::int64_t> checked_add/sub/mul(std::int64_t, std::int64_t)`
  plus a table-driven `main` (or GoogleTest) covering `INT64_MAX`, `INT64_MIN` and the
  zero/negative edge cases.
- **Break:** implement one operation naively first and let UBSan trip on overflow, then
  harden it with a pre-check in the wider type.
- **Explain:** why signed overflow cannot be detected *after* the fact, and which
  `<cstdint>`/`<limits>` tools make the check portable.
- **Done when:** every row of the boundary table passes and no UBSan report remains.

### S02 · `variant` + `optional` calculator
*[`12_modern_utilities.cpp`](../Refreshers/12_modern_utilities.cpp) · 30 min*

- **Build:** a token type `std::variant<int, char, std::monostate>`, a small
  shunting-yard or recursive-descent evaluator, `std::optional<double>` for division, and
  `std::visit` driven by the usual `overloaded` helper.
- **Break:** `std::get<int>` on the wrong alternative (`std::bad_variant_access`), then
  the same access with `std::get_if`; visit a `valueless_by_exception` variant if you can
  construct one.
- **Explain:** variant versus inheritance for a closed set of alternatives; what
  `monostate` buys you.
- **Done when:** `"3 + 4 * 2"` evaluates to `11` and `1/0` yields `std::nullopt`.

### S03 · Lambda capture matrix
*[`03_functions.cpp`](../Refreshers/03_functions.cpp) · 30 min*

- **Build:** one file proving what each form does: `[=]`, `[&]`, init-capture
  `[n = 0]() mutable`, move-capture of a `std::unique_ptr`, a generic
  `[](auto&&)` lambda, and an IIFE used to build a `const` lookup table.
- **Break:** capture a local by reference in a lambda that outlives the local
  (dangling — catch with ASan); show a `mutable` lambda keeping its own counter across
  calls, and contrast with `std::function` copies losing that state.
- **Explain:** the capture default pitfalls (`[=]` still captures `this` by pointer, and
  in C++20 members only via `[=]` are deprecated in favour of `[this]`/`[*this]`).
- **Done when:** a printed matrix of observed values matches your predictions exactly.

### S04 · Container-choice lab
*[`08_containers.cpp`](../Refreshers/08_containers.cpp) · 30 min*

- **Build:** one workload (insert at front, insert in the middle, find, erase) run
  against `std::vector`, `std::deque`, `std::list`, `std::map`, `std::unordered_map`;
  emit a table of measured microseconds plus the theoretical complexity of each cell.
- **Break:** invalidate a `vector` iterator by pushing past capacity, then show `reserve`
  preventing it; erase during iteration and fix with the `it = c.erase(it)` idiom.
- **Explain:** the "default to `vector`" argument, and the three cases that justify a
  different container.
- **Done when:** a measured table exists and each row has a one-sentence verdict.

### S05 · `string_view` tokenizer
*[`08_containers.cpp`](../Refreshers/08_containers.cpp) · 30 min*

- **Build:** `std::vector<std::string_view> split(std::string_view, char)` that allocates
  nothing per token, plus a whitespace-trimming variant and an empty-token policy you
  state explicitly.
- **Break:** return a `string_view` into a temporary `std::string` and use it — dangling;
  catch it with ASan and note where it was detected.
- **Explain:** ownership rules for views, when a parameter should be `string_view` versus
  `const std::string&`, and the null-termination trap.
- **Done when:** the tokenizer works and you have a demonstrated (then removed) dangle.

### S06 · Iterators and iterator categories
*[`08_containers.cpp`](../Refreshers/08_containers.cpp) · 30 min*

- **Build:** a forward iterator over a fixed array with the required `value_type` /
  `difference_type` / `iterator_category` typedefs; run `std::find` and `std::count`
  (accepted), then `std::sort` (should fail to compile); add `operator+`, `operator-`,
  `operator[]` to reach random-access and watch `std::sort` accept it.
- **Break:** delete the typedefs and read the error; then provide the C++20
  `iterator_concept` and use `std::ranges::sort`.
- **Explain:** which algorithm needs which category, and how ranges concepts encode it.
- **Done when:** both error messages (before/after) are captured in comments.

### S07 · Error-model ADR
*[`24_exceptions.cpp`](../Refreshers/24_exceptions.cpp) · 30 min*

- **Build:** `divide(a, b)` in three flavours — throws, `std::optional<double>`, and a
  `Result<T, E>`-style struct; run 1M failing calls through each and time them.
- **Break:** document (do not execute) what happens when an exception crosses an
  `extern "C"` boundary; try to compile a `noexcept` function that throws and run it.
- **Explain:** which flavour belongs in a hot path, in a public API, and at a `noexcept`
  boundary; the cost of exceptions when nothing is thrown.
- **Done when:** a ten-line ADR exists, quoting your own measured numbers.

### S08 · Rule-of-Five audit
*[`09_move_and_copyelision.cpp`](../Refreshers/09_move_and_copyelision.cpp) ·
[`07_value_categories.cpp`](../Refreshers/07_value_categories.cpp) · 30 min*

- **Build:** a raw-buffer class starting with only a destructor; add copy ctor, copy
  assignment, move ctor, move assignment; make assignment self-safe; print moved-from
  state after each operation.
- **Break:** rely on the implicitly generated copy after adding a destructor (double free
  under ASan), then choose deliberately between `= default` and `= delete`.
- **Explain:** why declaring a destructor suppresses implicit moves; what "valid but
  unspecified state" permits you to assume.
- **Done when:** self-assignment and post-move tests pass under ASan.

### S09 · Inheritance, slicing, `override`/`final`
*[`16_classes.cpp`](../Refreshers/16_classes.cpp) · 30 min*

- **Build:** `Shape` with a virtual destructor and a pure virtual `area()`, two derived
  classes, a `std::vector<std::unique_ptr<Shape>>`; add `override` everywhere and `final`
  to one class; construct one derived object in a `constexpr` context if it qualifies.
- **Break:** pass a derived object by value to a `Shape` parameter (slicing — wrong
  `area()`), then fix with `const Shape&`; delete a derived through a non-virtual base
  destructor and watch ASan report the leak.
- **Explain:** vtable/vptr in one paragraph; why `override` is not decoration.
- **Done when:** both the slicing and the destructor bug are reproduced, then fixed.

### S10 · Operator set for a value type
*[`02_storage_and_operators.cpp`](../Refreshers/02_storage_and_operators.cpp) · 30 min*

- **Build:** a `Money` type (or `Vec2`) with `+`, `+=`, unary `-`, `operator<=>`, a
  hidden-friend `operator<<`, and `explicit operator bool`; compile with `-Wconversion`.
- **Break:** make the converting constructor implicit and show an accidental
  `int` → `Money` conversion; measure prefix vs postfix `++` with a copy-counting type.
- **Explain:** why `operator<<` is a non-member friend, why prefix is cheaper, when
  `explicit` belongs on a conversion operator.
- **Done when:** no narrowing warnings remain and the copy counts are explained.

### S11 · `optional` / `variant` / `any` triage
*[`12_modern_utilities.cpp`](../Refreshers/12_modern_utilities.cpp) · 30 min*

- **Build:** model one config value (`"port"`) with each of the three; a
  `std::vector<std::any>` printer; a `variant`-based config map with `std::visit`.
- **Break:** `std::any_cast` to the wrong type (`std::bad_any_cast`); call `type()` on an
  empty `any`; `optional<T>::value()` on `nullopt`.
- **Explain:** when `any` signals a design smell, and closed-set (`variant`) versus
  open-set (`any`) modelling.
- **Done when:** a three-column decision table tells you which to reach for first.

### S12 · Strong exception guarantee
*[`24_exceptions.cpp`](../Refreshers/24_exceptions.cpp) · 30 min*

- **Build:** a fixed-capacity `Stack<T>` whose `push` constructs into a temporary and
  commits by `swap`; a `Throwing` test type that throws on its Nth copy; an invariant
  checker you call after every operation.
- **Break:** write a naive `push` that increments the size before constructing (invariant
  broken after a throw), and prove it with the invariant checker.
- **Explain:** the three guarantees, and which standard operations provide which (e.g.
  `vector::push_back` strong, `vector::insert` range strong only with nothrow move).
- **Done when:** the invariant check passes after an injected throw.

## D — Deep blocks (45–60 minutes)

### D01 · Vector-lite
*[`09_move_and_copyelision.cpp`](../Refreshers/09_move_and_copyelision.cpp) ·
[`08_containers.cpp`](../Refreshers/08_containers.cpp) · 60 min*

- **Build:** `size/capacity/reserve/push_back/emplace_back/clear/begin/end`, doubling
  growth, `noexcept` move ctor/assignment, correct destruction of elements.
- **Break:** reallocate with a copy-only element type that throws mid-way and show the
  strong guarantee holding; then make the move ctor `noexcept(false)` and re-measure
  whether reallocation copies instead of moves.
- **Explain:** growth-factor tradeoffs, why `emplace_back` is not automatically better,
  and the full iterator-invalidation table for the operations you implemented.
- **Done when:** it works with `std::unique_ptr<int>` as the element type.

### D02 · Perfect forwarding factory
*[`09_move_and_copyelision.cpp`](../Refreshers/09_move_and_copyelision.cpp) ·
[`07_value_categories.cpp`](../Refreshers/07_value_categories.cpp) · 45 min*

- **Build:** `make_widget(Args&&...)` forwarding into a constructor; a pair of overloads
  `f(T)` / `f(T&&)` that log which value category arrived; a `forward_and_log<T>` helper
  printing the deduced `T`.
- **Break:** write `return std::move(local);` and prove it defeats NRVO with an
  instrumented constructor counter; call `std::forward` on an lvalue and observe the
  moved-from original.
- **Explain:** reference collapsing, why a deduced `T&&` is a forwarding reference, and
  when `std::move` on a return value is actively harmful.
- **Done when:** an instrumented copy/move count table (with and without NRVO) is written
  down.

### D03 · Multi-TU library with target-based CMake
*[`05_compilation.cpp`](../Refreshers/05_compilation.cpp) ·
[`30_build_systems_cmake.cpp`](../Refreshers/30_build_systems_cmake.cpp) · 60 min*

- **Build:** `include/`, `src/`, `app/`, `tests/`; a target-based `CMakeLists.txt` with
  PUBLIC/PRIVATE/INTERFACE include directories, per-target warnings, and both a static and
  a shared build of the same library.
- **Break:** use `include_directories` with a hardcoded path and show it breaking on
  install; add `file(GLOB)` and show a newly added source being silently ignored.
- **Explain:** PUBLIC vs PRIVATE vs INTERFACE, what `install(EXPORT)` +
  `find_package` fix, and why consumers must not inherit your warnings.
- **Done when:** `nm -C` / `ldd` output shows exactly the symbols you intended to export.

### D04 · Build matrix and its tradeoffs
*[`30_build_systems_cmake.cpp`](../Refreshers/30_build_systems_cmake.cpp) ·
[`27_perf_optimization.cpp`](../Refreshers/27_perf_optimization.cpp) · 60 min*

- **Build:** CMake presets for `debug`, `release`, `release + ASan/UBSan`,
  `release + LTO`; one small benchmark binary; record runtime and binary size for each.
- **Break:** link an object built with `NDEBUG` against one built without, and explain the
  ODR/inline-function hazard that produces.
- **Explain:** when LTO pays off, why sanitizer builds are ~2× slower, why `-O2` and
  `-O3` differ on some loops.
- **Done when:** a four-row table with real numbers and a one-line interpretation each.

### D05 · Ranges lab
*[`32_ranges_views.cpp`](../Refreshers/32_ranges_views.cpp) · 45 min*

- **Build:** the same pipeline (`filter` → `transform` → `take`) as (a) a hand-written
  loop, (b) eager `std::transform` into a temporary vector, (c) `std::views`; benchmark
  all three over 1M elements; then `std::ranges::sort` with a projection.
- **Break:** build a view over a temporary container (dangling); build a view, mutate the
  underlying container, then iterate the view.
- **Explain:** laziness, why a pipeline is single-pass for input ranges only, and what
  changes when the view caches `begin()`.
- **Done when:** three timings are recorded plus a paragraph on when laziness *costs* you.

### D06 · `constexpr` unit system
*[`34_type_traits_metaprogramming.cpp`](../Refreshers/34_type_traits_metaprogramming.cpp) ·
[`03_functions.cpp`](../Refreshers/03_functions.cpp) · 45 min*

- **Build:** `Unit<M, S>` with `constexpr` addition (same dimensions only), `*` and `/` that
  add/subtract exponents, so `Meters / Seconds` *is* `MetersPerSecond`; a variable template
  alias; `static_assert` on a computed value at compile time.
- **Break:** `meters + seconds` must fail to compile — record the message; call a
  non-`constexpr` function inside a `constexpr` context.
- **Explain:** why `constexpr` functions replaced most recursive template metaprogramming
  here, and what "immediate function" adds in C++20.
- **Done when:** three `static_assert`s pass and the dimension error is quoted.

### D07 · SFINAE → concepts
*[`11_templates.cpp`](../Refreshers/11_templates.cpp) ·
[`34_type_traits_metaprogramming.cpp`](../Refreshers/34_type_traits_metaprogramming.cpp) ·
45 min*

- **Build:** an `std::enable_if` overload set for integral vs floating point, then the
  identical API with `concept Numeric` and a `requires` clause; plus a `requires`-expression
  concept for "has `.size()` and `.data()`".
- **Break:** call with a type satisfying neither and diff the two diagnostics; satisfy a
  concept only *partially* and observe the constraint failure chain.
- **Explain:** why concepts improve diagnostics, how `requires`-expressions short-circuit,
  and what subsumption gives you for free.
- **Done when:** both error messages are stored side by side with a comment on the
  difference.

### D08 · Pattern re-derivation (Observer, Strategy, CRTP)
*[`26_design_patterns.cpp`](../Refreshers/26_design_patterns.cpp) ·
[`17_advanced_oop.cpp`](../Refreshers/17_advanced_oop.cpp) · 60 min*

- **Build:** an Observer with `std::weak_ptr` observers that unregister on expiry; a
  Strategy-based sorter selecting the comparator at runtime; a CRTP `ObjectCounter` mixin.
  Then close the file and rewrite Observer from a blank page in 25 minutes.
- **Break:** hold `shared_ptr` on both sides of the Observer relationship (cycle → leak,
  confirm with ASan) and fix it with `weak_ptr` + `lock()`.
- **Explain:** which of the 17 patterns you would refuse to implement at work and why;
  what CRTP buys over virtual dispatch.
- **Done when:** the unaided second Observer compiles and passes the same test.

### D09 · PIMPL, NVI, and a stable interface
*[`17_advanced_oop.cpp`](../Refreshers/17_advanced_oop.cpp) ·
[`28_ffi_and_good_practices.cpp`](../Refreshers/28_ffi_and_good_practices.cpp) · 60 min*

- **Build:** a public header with `class Impl;` and `std::unique_ptr<Impl>`; an NVI base
  (`public` non-virtual `run()` calling a private/protected virtual `do_run()`); one
  `final` derived class. Then add a member to `Impl` and rebuild only the `.cpp`.
- **Break:** omit the out-of-line destructor (incomplete-type error) and read the message;
  copy the PIMPL class (double free) and then `= delete` the copies.
- **Explain:** what PIMPL buys for ABI stability and compile time, and what it costs per
  object; where NVI fits with `final`.
- **Done when:** the public header is byte-identical while `Impl` grew a member.

### D10 · Refactor by SRP and DIP
*[`18_solid.cpp`](../Refreshers/18_solid.cpp) ·
[`27_perf_optimization.cpp`](../Refreshers/27_perf_optimization.cpp) · 60 min*

- **Build:** start from a monolithic `process(std::vector<std::string>)` that parses,
  validates, computes and logs; write tests that pin the observable behaviour *first*;
  extract interfaces for each responsibility; inject them behind a factory.
- **Break:** do one refactor step *without* tests and introduce a silent behaviour change
  (e.g. trim order in the parser); show which test would have caught it.
- **Explain:** which principle each extraction served, and where dependency injection
  stops paying for itself.
- **Done when:** before/after test suites are identical and green with no test edits.

### D11 · GoogleTest and gmock retrofit
*[`25_testing.cpp`](../Refreshers/25_testing.cpp) · 45 min*

- **Build:** take any earlier drill and add a fixture, a `TEST_P` parameterised suite, one
  death test (or `EXPECT_THROW`), and one gmock-based collaborator; wire it into `ctest`.
- **Break:** write a test that passes for the wrong reason (asserting on a default value),
  then fix it so it fails first and passes after the fix.
- **Explain:** Arrange–Act–Assert, why a green test proves little without a red step, and
  what a death test can and cannot verify.
- **Done when:** `ctest` runs the suite and you have one demonstrated red→green cycle.

### D12 · C ABI, symbol visibility, versioning
*[`28_ffi_and_good_practices.cpp`](../Refreshers/28_ffi_and_good_practices.cpp) · 60 min*

- **Build:** an `extern "C"` create/destroy/handle API over a C++ class; build with
  `-fvisibility=hidden` and export only the API; add `get_version_major()`; guard the
  header with `#ifdef __cplusplus`.
- **Break:** add a field in the middle of a struct passed across the boundary, rebuild only
  the library, and show the layout break; fix it with a versioned struct carrying
  `struct_size`.
- **Explain:** why `std::string`, exceptions and RTTI must not cross a C boundary, and what
  name mangling does to your symbol names.
- **Done when:** the versioned-struct demo works with "old caller, new library".

### D13 · Expression templates
*[`23_advanced_templates.cpp`](../Refreshers/23_advanced_templates.cpp) · 60 min*

- **Build:** a `Vec` with `operator[]`, plus `VecBinaryOp` / `VecScalarOp` expression nodes
  that only evaluate in `operator=`; count element-wise passes.
- **Break:** store the child expression **by value** instead of `const&` — the temporaries
  are copied and results go wrong; explain exactly why.
- **Explain:** why Eigen/Blaze build on this, and what it costs in debuggability and compile
  time.
- **Done when:** the pass counter shows 1 pass for the expression version and N for the
  naive chained version.

### D14 · Cache, false sharing, branches
*[`29_low_level.cpp`](../Refreshers/29_low_level.cpp) · 60 min*

- **Build:** an AoS vs SoA loop over 1M elements; two counters in two threads, once as
  adjacent `int`s and once `alignas(64)`; a sum loop over a sorted vs a shuffled array.
- **Break:** remove the padding from the two counters and re-measure the multithreaded
  time — quantify the false-sharing penalty, then restore it.
- **Explain:** cache-line size, what the hardware prefetcher needs to work, and the cost of
  a mispredicted branch versus a cache miss.
- **Done when:** three before/after measurements exist, each with a one-line cause.

## X — Systems blocks (60–90 minutes)

### X01 · POSIX fd RAII
*[`19_posix_apis.cpp`](../Refreshers/19_posix_apis.cpp) · 60 min*

- **Build:** a move-only `UniqueFd` with `-1` sentinel handling, `std::system_error` on
  failure, and `O_CLOEXEC`; write a temp file and read it back only through the wrapper.
- **Break:** forget one `close` (find the leak with `lsof`/`/proc/<pid>/fd`), then
  double-close and observe `EBADF`.
- **Explain:** fd vs `FILE*` vs `std::fstream`; why `O_CLOEXEC` matters once `fork`/`exec`
  is in play.
- **Done when:** the round-trip works and `lsof` shows no fd growth in a 1000-iteration
  loop.

### X02 · `fork`/`exec` mini-shell
*[`21_system_calls.cpp`](../Refreshers/21_system_calls.cpp) · 75 min*

- **Build:** a read–tokenise–`fork` loop: child calls `execvp`, parent `waitpid`s and
  reports `WIFEXITED`/`WEXITSTATUS`; support a `cd` builtin that must therefore run in the
  parent.
- **Break:** skip `waitpid` and show the zombie in `ps`; make `execvp` fail without calling
  `_exit` and watch the child run the parent's loop again.
- **Explain:** why the child must `_exit` on exec failure, why `execvp` takes an argv array,
  and where the fd table is inherited.
- **Done when:** `false` reports exit code 1, `ls` works, an unknown command reports cleanly
  and `ps` shows no zombies.

### X03 · `mmap` versus `read()`
*[`21_system_calls.cpp`](../Refreshers/21_system_calls.cpp) ·
[`19_posix_apis.cpp`](../Refreshers/19_posix_apis.cpp) · 75 min*

- **Build:** generate a 100 MB file, then checksum it twice — once with `read()` into a
  heap buffer, once with `mmap` over the file and a plain pointer walk; time both.
- **Break:** `munmap` before the walk (SIGSEGV); map `PROT_READ` and try to write; change
  the file through `mmap` and forget `msync`/`MAP_SHARED`.
- **Explain:** who takes the page faults, when `mmap` wins (random access, large files,
  zero-copy sharing), when it loses (small files, write-heavy, portability).
- **Done when:** two timings plus a stated crossover point.

### X04 · Signals, properly
*[`21_system_calls.cpp`](../Refreshers/21_system_calls.cpp) · 75 min*

- **Build:** `sigaction` with `SA_SIGINFO` for `SIGINT`, and a `SIGCHLD` handler that reaps
  in a `waitpid(-1, &st, WNOHANG)` loop; a `volatile sig_atomic_t` (or `std::atomic_flag`)
  shutdown flag polled by the main loop.
- **Break:** call `std::cout`/`malloc` inside the handler and document why it is unsafe;
  drop `SA_RESTART` and observe `EINTR` from a blocking read.
- **Explain:** async-signal-safety, why the `WNOHANG` reap loop exists, and the
  difference between `signal()` and `sigaction()`.
- **Done when:** five short-lived children leave no zombies and the read path handles
  `EINTR`.

### X05 · IPC menu
*[`22_network_ipc.cpp`](../Refreshers/22_network_ipc.cpp) · 90 min*

- **Build:** a working pair for each of: anonymous `pipe`, `FIFO`, `shm_open` + `mmap`,
  POSIX message queue (`mq_open`), and a named semaphore; then a comparison table
  (data type, direction, persistence, synchronisation primitive).
- **Break:** read from an empty pipe without `O_NONBLOCK` (blocks forever); race two
  writers on shared memory with no semaphore and see the lost update.
- **Explain:** which mechanism you would pick for a log shipper, and which for a
  cross-process request queue.
- **Done when:** five pairs work and the decision table is filled in by you.

### X06 · Length-prefixed TCP with framing
*[`22_network_ipc.cpp`](../Refreshers/22_network_ipc.cpp) · 90 min*

- **Build:** 4-byte big-endian length prefix, `send_all`/`recv_all` loops that handle
  partial I/O and `EINTR`, `poll()` with a timeout, clean shutdown; a client that sends
  three messages.
- **Break:** assume `recv` returns a whole message (it does not), then send a length prefix
  claiming 4 GB and make sure the receiver rejects it without allocating.
- **Explain:** streams versus messages, why `MSG_WAITALL` is not a framing fix, how
  endianness and struct layout leak into wire formats.
- **Done when:** frames survive a client that deliberately `send`s 1 byte at a time.

### X07 · `dlopen` plugin with a versioned C ABI
*[`28_ffi_and_good_practices.cpp`](../Refreshers/28_ffi_and_good_practices.cpp) · 90 min*

- **Build:** a plugin `.so` exporting a versioned `struct PluginApi { uint32_t struct_size;
  const char* name; int (*run)(void*); }`; a host that `dlopen`s it, validates
  `struct_size`, and runs it; plus a `dlerror()` path for a missing symbol.
- **Break:** simulate an *older* plugin (smaller `struct_size`) and confirm the host refuses
  it gracefully instead of reading past the end.
- **Explain:** why `std::string`, exceptions and RTTI must not cross the boundary, and how
  `-fvisibility=hidden` interacts with `dlsym`.
- **Done when:** one host binary runs two plugin versions, one of which it partially
  rejects.

### X08 · Concurrency hardening
*[`14_threads.cpp`](../Refreshers/14_threads.cpp) ·
[`31_advanced_concurrency.cpp`](../Refreshers/31_advanced_concurrency.cpp) · 90 min*

- **Build:** a bounded MPMC queue with `std::jthread` workers and `std::stop_token`;
  graceful drain on stop; then run the whole thing under TSan.
- **Break:** read the size without the mutex (seed a race), let TSan point at the exact
  lines, then fix and re-run; then break the condition-variable protocol (missing `notify`
  → lost wake-up, missing predicate loop → spurious wake-up).
- **Explain:** the CV protocol (`unique_lock` + predicate loop + notify), why
  `stop_token` beats a `bool` flag, and what `-fsanitize=thread` cannot see.
- **Done when:** TSan is clean and no tasks are lost across 10 runs.

### X09 · Async composition
*[`15_async.cpp`](../Refreshers/15_async.cpp) · 75 min*

- **Build:** the same task via `std::async`, via `packaged_task` + `std::thread`, and via
  `promise`/`future`; a tiny `when_all` over `std::vector<std::future<int>>` that rethrows
  the first exception; a `shared_future` broadcast to two readers.
- **Break:** call `get()` twice on a `std::future` (`future_error`); throw inside a
  `packaged_task` and read the exception out of the future; drop a `std::async` future and
  observe the destructor blocking.
- **Explain:** single-consumer futures vs `shared_future`, `launch::async` vs
  `launch::deferred`, and why `std::async` is a poor thread-pool substitute.
- **Done when:** `when_all` returns every result and propagates exactly one exception.

### X10 · Platform abstraction for I/O
*[`19_posix_apis.cpp`](../Refreshers/19_posix_apis.cpp) ·
[`20_windows_apis.cpp`](../Refreshers/20_windows_apis.cpp) · 75 min*

- **Build:** an `IFile` interface with `open/read/write/close`; a POSIX implementation over
  `UniqueFd` (reuse X01); a `#ifdef _WIN32` implementation mapping a `HANDLE`; a factory
  that returns the right one.
- **Break:** first write the `#ifdef`s inline in the business logic, then collapse them into
  the factory and count how many places you removed.
- **Explain:** fd vs `HANDLE` differences (`int` vs pointer, `read`/`WriteFile`, error
  reporting), path separators, text vs binary mode.
- **Done when:** the business-logic file contains zero `#ifdef _WIN32`.

## P — Peripheral blocks (90+ minutes)

### P01 · Coroutine generator
*[`10_modern_cpp.cpp`](../Refreshers/10_modern_cpp.cpp) · 90 min*

- **Build:** a `Generator<T>` with a nested `promise_type` (`initial_suspend`,
  `final_suspend`, `yield_value`, `return_object`, `unhandled_exception`), consumed with a
  range-for over five values.
- **Break:** make `final_suspend` return `suspend_always` without destroying the handle
  (leak — ASan); explain the frame lifetime rule you just violated.
- **Explain:** what `co_await` compiles to, why allocation can be elided, and what
  `std::generator` (C++23) gives you for free.
- **Done when:** a leak-free generator yields the expected sequence under ASan.

### P02 · Allocator comparison
*[`33_allocators_memory.cpp`](../Refreshers/33_allocators_memory.cpp) ·
[`29_low_level.cpp`](../Refreshers/29_low_level.cpp) · 90 min*

- **Build:** `std::list<int>` (or a `vector` of small nodes) with the default allocator, a
  fixed-size pool, a bump/arena allocator, and `std::pmr::monotonic_buffer_resource`;
  100k inserts each, timed and memory-footprinted.
- **Break:** free a single object from the arena and explain why the design forbids it; also
  show `pmr::vector` inside a `monotonic_buffer_resource` never deallocating.
- **Explain:** when a custom allocator earns its complexity, and how provenance/alignment
  rules constrain what you may implement.
- **Done when:** a four-row measurement plus a written recommendation.

### P03 · Package manager trial
*[`30_build_systems_cmake.cpp`](../Refreshers/30_build_systems_cmake.cpp) · 90 min*

- **Build:** add `fmt` (or `spdlog`) to the D03 project through vcpkg **or** Conan; document
  the offline fallback (`FetchContent` or a vendored subtree).
- **Break:** pin an exact version and show the reproducibility benefit by reconfiguring in a
  clean build directory; then unpin and observe the drift.
- **Explain:** source vs binary packages, toolchain-file integration, and what supply-chain
  risk you accept by using either.
- **Done when:** a from-scratch configure in a second build directory succeeds with no manual
  steps.

### P04 · Win32 / MFC skim — **P3, optional**
*[`20_windows_apis.cpp`](../Refreshers/20_windows_apis.cpp) ·
[`MFC/`](../Refreshers/MFC) · 90 min*

- **Build:** read the Win32 chapter and the `MFC/` tree and write a ten-bullet summary of
  what is genuinely C++ versus what is framework plumbing; add one Win32 call behind
  `#ifdef _WIN32` inside X10's abstraction.
- **Break:** compile the `#ifdef` branch on Linux and confirm the preprocessor excludes it
  (that is the whole point of X10).
- **Explain:** when MFC is still relevant (legacy maintenance), and why it is out of scope
  for a modern interview loop.
- **Done when:** the summary exists and the cross-platform file still builds on Linux.

### P05 · Property-based tests and a fuzzer
*[`25_testing.cpp`](../Refreshers/25_testing.cpp) · 90 min*

- **Build:** invariant-based tests for the LRU cache — "after `put(k,v)`, `get(k)` returns
  `v`" and "capacity is never exceeded" — driven by a loop of random operations; then a
  libFuzzer harness (or a seeded random harness with shrinking) over S12's stack or a TLV
  decoder.
- **Break:** plant a bug the fuzzer can find (an off-by-one in the length check) and let it
  produce a crashing input; minimise it by hand and explain why shrinking matters.
- **Explain:** what a corpus buys you across runs, and when property tests beat
  example-based tests.
- **Done when:** one seeded bug is discovered, minimised and fixed, with the input kept.

## Six-week schedule

Runs alongside [`practice_plan.md`](practice_plan.md); the "Plan days" column points at that
file's day numbers so nothing has to be renumbered.

| Week | Theme | Drills | ≈ Time | Plan days |
|------|-------|--------|--------|-----------|
| 1 | Semantic reactivation | W01–W14 (two per day) | 3.5 h | 1–7 |
| 2 | Value semantics + build | S01, S05, S08, S12, D01, D02 | 4.5 h | 8–14 |
| 3 | Design and modelling | S09, S10, D08, D09, D10, D07 | 4.5 h | 15–21 |
| 4 | Tooling, ABI, measurement | D03, D04, D11, D12, D14, D05 | 5.5 h | 22–28 |
| 5 | Systems block | X01, X02, X04, X06, X08 | 6.5 h | 29–30 + overflow |
| 6 | Spaced re-derivation | S02, S11, D06, X09 + 3 weakest re-run unaided | 3 h | after day 30 |

Cadence: **5 sessions of 45 minutes per week** — one drill per weekday, two at the weekend.
Week 1 is the exception: its 14 warm-ups are 15-minute blocks, two per day. If a week
slips, drop from the bottom of that week's list; never drop the week-6 re-derivation, that
is where fixation actually happens.

### 20-hour route (P0/P1 only)

When there is no time for the full catalogue, this subset carries the highest signal in
≈20 hours:

1. **Warm-ups, 2 h:** W01, W02, W04, W05, W06, W07, W11, W12.
2. **Standards, 3 h:** S01, S05, S07, S08, S10, S12.
3. **Deep, 11 h:** D01, D02, D03, D05, D06, D07, D09, D10, D11, D12, D14.
4. **Systems, 5 h:** X01, X02, X04, X06.

The P block is excluded on this route; it is P2/P3 by design.

## Re-verification rules

Every drill is re-run, not re-read. Use the same commands everywhere so results stay
comparable.

```sh
# warnings baseline
g++ -std=c++20 -Wall -Wextra -Wpedantic -g drill.cpp -o /tmp/drill && /tmp/drill

# memory errors + undefined behaviour
g++ -std=c++20 -g -fsanitize=address,undefined -fno-omit-frame-pointer \
    drill.cpp -o /tmp/drill_asan && /tmp/drill_asan

# data races (never combined with ASan)
g++ -std=c++20 -g -fsanitize=thread drill.cpp -o /tmp/drill_tsan -pthread && /tmp/drill_tsan

# any multithreaded drill
g++ -std=c++20 -Wall -Wextra -g drill.cpp -o /tmp/drill -pthread
```

Log one line per drill — this is the only artefact that proves fixation:

```
2026-03-04  D01  vector-lite   surprise: noexcept(false) move made reallocation copy
2026-03-06  D01  re-run D+2    from scratch, no notes: passed (growth table from memory)
2026-03-11  D01  re-run D+7    passed; kept the invalidation table in NOTES.md
```

Rules:

- **D+2 and D+7 re-runs are unaided.** No `Refreshers`, no previous solution. If it does not
  compile from memory, that *is* the finding.
- A drill counts as done only when the "Break" step produced a diagnostic you can explain.
  A green build alone means you typed, not learned.
- Keep the diagnostics (sanitizer reports, linker errors, `static_assert` output) in the
  file as comments — they are the highest-value part of the notes.
- Re-run the week-6 set once a quarter; anything rusty goes back into rotation.

## Reverse index — chapter to drill

| Refreshers file | Drills |
|-----------------|--------|
| `00_basic_types.cpp` | W01, W02, S01 |
| `01_conditionals_and_loops.cpp` | W03 |
| `02_storage_and_operators.cpp` | W04, W05, W06, S10 |
| `03_functions.cpp` | W07, W08, S03, D06 |
| `04_pointer_basics.cpp` | W09, W10, X01 |
| `05_compilation.cpp` | W11, D03 |
| `06_includes_and_namespaces.cpp` | W12 |
| `07_value_categories.cpp` | S08, D02 |
| `08_containers.cpp` | S04, S05, S06, D01 |
| `09_move_and_copyelision.cpp` | S08, D01, D02 |
| `10_modern_cpp.cpp` | W13, P01 |
| `11_templates.cpp` | D07, D08 |
| `12_modern_utilities.cpp` | W14, S02, S11 |
| `13_smart_pointers.cpp` | S08, existing B rows |
| `14_threads.cpp` | X08, existing A rows |
| `15_async.cpp` | X09 |
| `16_classes.cpp` | S09, D09 |
| `17_advanced_oop.cpp` | D08, D09 |
| `18_solid.cpp` | D10, existing B row |
| `19_posix_apis.cpp` | X01, X03, X10 |
| `20_windows_apis.cpp` | X10, P04 |
| `21_system_calls.cpp` | X02, X03, X04 |
| `22_network_ipc.cpp` | X05, X06 |
| `23_advanced_templates.cpp` | D13 |
| `24_exceptions.cpp` | S07, S12 |
| `25_testing.cpp` | D11, P05 |
| `26_design_patterns.cpp` | D08, existing A row |
| `27_perf_optimization.cpp` | D04, D10 |
| `28_ffi_and_good_practices.cpp` | D09, D12, X07 |
| `29_low_level.cpp` | D14, P02 |
| `30_build_systems_cmake.cpp` | D03, D04, P03 |
| `31_advanced_concurrency.cpp` | X08, existing A rows |
| `32_ranges_views.cpp` | D05 |
| `33_allocators_memory.cpp` | P02, existing A row |
| `34_type_traits_metaprogramming.cpp` | W14, D06, D07 |
| `MFC/` | P04 |
| `_cpp_review.cpp` | S08, D01, X08, README §6a–6c |

Drill IDs are stable. If you restructure this file, keep the IDs and update the
cross-references in [`exercises.md`](exercises.md) (table B) and
[`readiness_scorecard.md`](readiness_scorecard.md) (theory-fixation section).

