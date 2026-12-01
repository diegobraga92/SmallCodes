# C++ track — ladder, catalogue, drills and plan

The C++ interview-prep track for **senior C++ / systems / backend** roles: 43 numbered
programs in one ladder, the catalogue that explains them, 55 time-boxed theory drills, the
30-day plan, the readiness checklist and the reference-only material that is deliberately
not numbered. The programs live next door in `practices/`; this file is the whole written
track, so no sentence here points at a second document that can drift out of date.

**Sources:** two prep PDFs — *C++ and Rust Coding Interview Exercises* (§1 core, §2 C++
drills, §4 order) and *Senior Engineer Interview Preparation* (Topics 3, 4, 7) — plus the
original `ideas.txt` (30 senior-scoped C++ challenges, kept as API sketches in §10).

**Status: 43 of 43 implemented** — `main.cpp`, a registered test, a demo and a README per
item. [`practices/000 --- INDEX.md`](<practices/000 --- INDEX.md>) is the generated ledger
(state, box, provenance per row); this file carries the reasoning, the scope and the drill
mapping.

## Contents

| § | What is here |
|---|--------------|
| [1](#1-read-this-first) | Read this first — the working method |
| [2](#2-checking-the-work) | Checking the work — the gates |
| [3](#3-the-ladder) | The ladder — tiers, numbering, the item contract |
| [4](#4-the-catalogue) | The catalogue — all 43 items in three tables |
| [5](#5-theory-drills) | Theory drills — 55 drills, coverage matrix, schedule |
| [6](#6-the-30-day-plan) | The 30-day plan |
| [7](#7-readiness-scorecard) | Readiness scorecard |
| [8](#8-reference-material-not-numbered) | Reference material — not numbered, and why |
| [9](#9-conventions) | Conventions |
| [10](#10-appendix--api-sketches) | Appendix — API sketches from `ideas.txt` |

## 1. Read this first

- Start with [`000 --- INDEX.md`](<practices/000 --- INDEX.md>) and work **in number
  order** — the ordering is the curriculum. §4 gives the six-item first pass when you want
  the shortest high-signal route.
- Use §5 for theory: a 15-minute warm-up before a coding session, a longer drill when a
  chapter feels shaky. Each INDEX row lists its drills, and the Drills column in §4 links
  straight to them.
- Check §8 before assuming an existing file is an exercise — several are reference-only
  because they need `protoc`, a Windows SDK or an uninstalled HTTP stack.
- Follow §6 as a sequence, but adjust it on mock-interview results rather than on taste.
- Treat each deliverable as **evidence of readiness** — not merely time spent studying.
- For project stories, distinguish your personal contribution from team outcomes and
  **never invent metrics or implementation details**.

### How to practise one exercise

For each 30–60 minute session:

1. Spend 5 minutes designing the API on paper first.
2. Write clean, modern C++ (C++17 minimum; reach for C++20/23 where relevant).
3. Add minimal tests (or a test `main`).
4. Explain the tradeoffs aloud: why this container, why this synchronisation, which
   exception-safety guarantee, what the complexity is.
5. Explain how you would productionise it.

That last step is what separates senior from mid-level candidates.

Before the session, spend 5 minutes on a **recall warm-up** from §5's W block:
reconstruct one rule or snippet from memory, then diff it against the chapter.

## 2. Checking the work

[`../catalog/ladder.toml`](../catalog/ladder.toml) is the single source of truth: the INDEX
is generated from it, and `verify.py` proves that numbers, directories, links and indexes
agree. New slots get the next free number; existing numbers never move.

```sh
cmake -S cpp/practices -B cpp/practices/build     # configure
cmake --build cpp/practices/build -j              # build
ctest --test-dir cpp/practices/build --output-on-failure
cmake -S cpp/practices -B cpp/practices/build-asan -DLADDER_SANITIZE=ON   # ASan/UBSan
python3 catalog/gen_index.py                      # regenerate practices/000 --- INDEX.md
python3 catalog/verify.py --strict                 # numbering + links + contract + study debt
```

An item `NNN --- slug/` must contain `main.cpp` and a `CMakeLists.txt` that registers at
least one `add_test`; the umbrella project picks it up in number order with no edit. `main`
dispatches on `--selftest`, so `ctest` and a hand-run `./<slug> --selftest` exercise identical
code. The full contract — doc header, `namespace ladder`, the `check`/`check_eq` pair, no
`TODO`, determinism, silent `-Wall -Wextra -Wpedantic` — is in
[`../docs/ARTEFACT.md`](../docs/ARTEFACT.md), and `verify.py --strict` is the release gate.
Item `037` (sanitizers) is built with `-DLADDER_SANITIZE=ON`.

## 3. The ladder

Every exercise is a directory named `NNN --- slug`, numbered by **increasing difficulty** —
`001` is the Rule of Five, `043` is a C++20 coroutine mini-task. Numbers are permanent: they
never shift and are never reused, so a reserved slot costs nothing and leaves no broken
directory behind.

| Tier | Numbers | Theme |
|------|---------|-------|
| T0 | 001–006 | Value semantics, RAII, error modelling |
| T1 | 007–018 | Containers and algorithmics |
| T2 | 019–022 | Templates, type erasure, parsing |
| T3 | 023–029 | Concurrency and synchronisation |
| T4 | 030–035 | Protocols, parsing, resilience |
| T5 | 036–039 | Memory, allocation, diagnosis |
| T6 | 040–043 | Design and senior judgement |

**All 43 are implemented** and part of the umbrella build; there is no `planned` row left.
Inside a tier the order runs deterministic → stateful → concurrent → I/O → design, which is
also the order to practise them in. `practices/auto_car/` stays an unnumbered project: it is
the only place with a real CMake **and** Bazel setup, and it is meant to be read, not
re-written.

## 4. The catalogue

The tables below keep the ladder numbers but group the items **by theme and priority**, so a
theme can be practised in isolation without losing its place in the ladder. Each row gives
the scope and the senior signal, the interview box, the drills that fixate the theory behind
it, and the seed (or refresher chapter) the item grew out of. The `#` cell links to the item;
state, box and provenance per row live in the generated INDEX.

| Priority | Meaning |
|----------|---------|
| **P0** | Practice first — highest signal for senior loops. |
| **P1** | Important next. |
| **P2** | Specialised / advanced. |
| **P3** | Defer unless the target role demands it. |

Times are approximate interview-sized sessions (45–60 min box, including basic testing).
Advanced topics (lock-free queues, custom async executors) deserve separate learning sessions
rather than a forced interview-length limit. A row whose `#` cell is `—` is not an artefact
at all: it is a theory-fixation drill that earns its place in the catalogue by carrying
senior signal, and its step-by-step version is in §5.

### A. Core system exercises

| # | P | Exercise | Scope / senior signal | Time | Drills | Seed / reference |
|---|----|----------|----------------------|------|--------|------------------|
| [024](<practices/024 --- bounded_blocking_queue>) | P0 | Bounded blocking queue | Blocking push/pop, close, blocked waiters; move-only values; `std::condition_variable`, spurious wakeups. | 45–60 min | [X08](#x08--concurrency-hardening) | [`31_advanced_concurrency.cpp`](refreshers/31_advanced_concurrency.cpp) |
| [025](<practices/025 --- thread_pool>) | P0 | Thread pool | Submit tasks, return results, propagate errors, shut down gracefully; condition variables, work stealing only as discussion. | 45–60 min | [D02](#d02--perfect-forwarding-factory), [X08](#x08--concurrency-hardening) | [`thread_pool.cpp`](examples/thread_pool.cpp), [`14_threads.cpp`](refreshers/14_threads.cpp) |
| [008](<practices/008 --- lru_cache>) | P0 | LRU cache | O(1) average get/put and capacity eviction; `unordered_map` + `list`, iterator stability, move semantics. | 30–45 min | [S04](#s04--container-choice-lab) | [`08_containers.cpp`](refreshers/08_containers.cpp) |
| [030](<practices/030 --- tlv_binary_protocol>) | P0 | TLV binary protocol | Encode/decode type-length-value messages; validate bounds, endianness, malformed input. | 40–60 min | [W06](#w06--the-cast-taxonomy), [S05](#s05--string_view-tokenizer) | [`bin_parser.cpp`](examples/bin_parser.cpp), [`packet_receiver.cpp`](examples/packet_receiver.cpp) |
| [032](<practices/032 --- backup_manifest_diff>) | P0 | Backup manifest diff | Compare two manifests and report added/deleted/modified; start without filesystem scanning. | 40–60 min | [S07](#s07--error-model-adr) | — |
| [034](<practices/034 --- token_bucket_rate_limiter>) | P1 | Token bucket rate limiter | `try_acquire`, time-based refill, injectable clock, then synchronisation; `std::chrono` precision. | 30–45 min | [X08](#x08--concurrency-hardening) | — |
| [035](<practices/035 --- circuit_breaker>) | P1 | Circuit breaker | Closed/open/half-open states, failure thresholds, reset timeout; enum vs class hierarchy. | 40–60 min | [W02](#w02--enum-class-underlying-types-bit-flags), [D08](#d08--pattern-re-derivation-observer-strategy-crtp) | [`26_design_patterns.cpp`](refreshers/26_design_patterns.cpp) |
| [031](<practices/031 --- length_prefixed_tcp_framing>) | P1 | Length-prefixed TCP framing | Handle partial reads/writes and malformed frames before a full server. | 45–60 min | [X06](#x06--length-prefixed-tcp-with-framing) | [`22_network_ipc.cpp`](refreshers/22_network_ipc.cpp) |
| [033](<practices/033 --- retry_backoff_jitter>) | P1 | Retry with backoff and jitter | Bound attempts, classify retryable errors, inject delays, add cancellation; perfect forwarding, `noexcept`. | 30–45 min | [D02](#d02--perfect-forwarding-factory) | — |
| [009](<practices/009 --- ttl_kv_store>) | P1 | TTL key-value store | get/set/delete + expiry with a deterministic clock; add snapshots later; `string` vs `string_view`. | 40–60 min | [S04](#s04--container-choice-lab), [S05](#s05--string_view-tokenizer) | [`08_containers.cpp`](refreshers/08_containers.cpp) |
| [010](<practices/010 --- ring_buffer>) | P1 | Ring buffer | Fixed capacity, wraparound/overwrite semantics; blocking mode as an extension. | 30–45 min | [S04](#s04--container-choice-lab) | [`circ_buffer.cpp`](examples/circ_buffer.cpp) |
| [011](<practices/011 --- merge_k_sorted_streams>) | P1 | Merge k sorted streams | Priority queue, custom ordering, empty streams, complexity. | 30–45 min | [S04](#s04--container-choice-lab) | — |
| [026](<practices/026 --- producer_consumer>) | P1 | Producer–consumer system | One producer, many consumers; data-race avoidance, graceful shutdown. | 40–60 min | [X08](#x08--concurrency-hardening) | [`thread_queue.cpp`](examples/thread_queue.cpp), [`request_queue.cpp`](examples/request_queue.cpp) |
| [023](<practices/023 --- threadsafe_counter>) | P1 | Thread-safe counter | `std::mutex` vs `std::atomic<size_t>`; false sharing, memory-ordering basics. | 20–30 min | [D14](#d14--cache-false-sharing-branches), [X08](#x08--concurrency-hardening) | [`31_advanced_concurrency.cpp`](refreshers/31_advanced_concurrency.cpp) |
| [039](<practices/039 --- consistent_hashing_ring>) | P2 | Consistent hashing ring | Virtual nodes, deterministic key placement, node add/remove. | 40–60 min | [S04](#s04--container-choice-lab) | — |
| [028](<practices/028 --- timer_heap_scheduler>) | P2 | Timer heap / timer wheel | Min-heap schedule/cancel/expire first; defer a full timer wheel. | 45–60 min | [X08](#x08--concurrency-hardening) | — |
| [027](<practices/027 --- event_bus_observer>) | P2 | Event bus / observer | subscribe/unsubscribe/publish; callback lifetime, `weak_ptr`, reentrancy. | 40–60 min | [D08](#d08--pattern-re-derivation-observer-strategy-crtp) | [`observer.cpp`](examples/observer.cpp), [`event_dispatcher.cpp`](examples/event_dispatcher.cpp) |
| [029](<practices/029 --- lockfree_spsc_queue>) | P2 | Lock-free SPSC queue | Atomics + memory ordering; attempt only after the blocking queue. | 60+ min | [D14](#d14--cache-false-sharing-branches), [X08](#x08--concurrency-hardening) | [`31_advanced_concurrency.cpp`](refreshers/31_advanced_concurrency.cpp) |
| [041](<practices/041 --- metrics_collector>) | P2 | Metrics collector | Counters/gauges; thread safety, API ergonomics, lock granularity. | 30–45 min | [D14](#d14--cache-false-sharing-branches), [X08](#x08--concurrency-hardening) | — |
| [036](<practices/036 --- arena_allocator>) | P2 | Memory pool / arena allocator | Fixed-size blocks; fragmentation, custom allocator interface, alignment. | 40–60 min | [P02](#p02--allocator-comparison) | [`33_allocators_memory.cpp`](refreshers/33_allocators_memory.cpp) |
| [038](<practices/038 --- deduplicator_bounded_memory>) | P2 | Deduplicator with bounded memory | Stream strings, dedupe within a memory bound; Bloom-filter discussion, false positives. | 30–45 min | [P05](#p05--property-based-tests-and-a-fuzzer) | — |
| [040](<practices/040 --- domain_model_invariants>) | P2 | Domain model with invariants | e.g. `BankAccount` (no negative balance, immutable ID); private ctors, factory methods. | 30–45 min | [S09](#s09--inheritance-slicing-overridefinal), [S10](#s10--operator-set-for-a-value-type) | [`16_classes.cpp`](refreshers/16_classes.cpp), [`17_advanced_oop.cpp`](refreshers/17_advanced_oop.cpp) |
| [042](<practices/042 --- refactor_bad_api>) | P2 | Refactor a bad API | Turn `vector<string> process(vector<string>)` into clear ownership, naming, error modeling. | 30–45 min | [D10](#d10--refactor-by-srp-and-dip), [S07](#s07--error-model-adr) | [`18_solid.cpp`](refreshers/18_solid.cpp) |

### B. C++ language & tooling drills

| # | P | Exercise | Scope / senior signal | Time | Drills | Seed / reference |
|---|----|----------|----------------------|------|--------|------------------|
| [002](<practices/002 --- raii_file_wrapper>) | P0 | RAII file descriptor / socket wrapper | Ownership, move construction/assignment, invalid-handle handling; acquisition in ctor, exception safety. | 30–45 min | [X01](#x01--posix-fd-raii), [W10](#w10--newdelete-discipline) | [`13_smart_pointers.cpp`](refreshers/13_smart_pointers.cpp), [`ffi_raii_inference_handle.cpp`](examples/ffi_raii_inference_handle.cpp) |
| [007](<practices/007 --- dynamic_vector_lite>) | P1 | `std::vector`-like dynamic array | size/capacity/reserve/push_back; exception safety; inline storage (SmallVector) discussion. | 45–60 min | [D01](#d01--vector-lite), [S12](#s12--strong-exception-guarantee) | [`generic_container.cpp`](examples/generic_container.cpp) |
| [001](<practices/001 --- move_semantics_rule_of_five>) | P1 | Move semantics / Rule of Five | Fix copy/move/dtor, test self-assignment and moved-from; value categories, copy elision. | 30–45 min | [S08](#s08--rule-of-five-audit), [W10](#w10--newdelete-discipline) | [`09_move_and_copyelision.cpp`](refreshers/09_move_and_copyelision.cpp), [`07_value_categories.cpp`](refreshers/07_value_categories.cpp) |
| [037](<practices/037 --- sanitizer_debugging>) | P1 | Sanitizer debugging | Diagnose a small use-after-free, data race, or UB issue (ASan/TSan/UBSan). | 30–45 min | [D14](#d14--cache-false-sharing-branches), [P05](#p05--property-based-tests-and-a-fuzzer) | [`25_testing.cpp`](refreshers/25_testing.cpp), [`27_perf_optimization.cpp`](refreshers/27_perf_optimization.cpp) |
| [019](<practices/019 --- type_erasure_mini_function>) | P2 | Type-erasure wrapper (mini `std::function`) | Type erasure + virtual dispatch; heap-allocation tradeoffs; small-buffer optimisation optional. | 45–60 min | [D02](#d02--perfect-forwarding-factory), [S03](#s03--lambda-capture-matrix) | [`23_advanced_templates.cpp`](refreshers/23_advanced_templates.cpp) |
| [020](<practices/020 --- sfinae_to_concepts>) | P2 | SFINAE / concepts | Constraints and overload selection; implement a small exercise if role-relevant. | 40–60 min | [D07](#d07--sfinae--concepts), [W14](#w14--static_assert-traits-detection-idiom) | [`template_sfinae.cpp`](examples/template_sfinae.cpp), [`34_type_traits_metaprogramming.cpp`](refreshers/34_type_traits_metaprogramming.cpp) |
| [016](<practices/016 --- stl_compatible_iterator>) | P2 | Custom STL-compatible iterator | Iterator traits, categories, STL compatibility. | 30–45 min | [S06](#s06--iterators-and-iterator-categories) | [`file_int_iter.cpp`](examples/file_int_iter.cpp) |
| [017](<practices/017 --- string_view_pitfalls>) | P1 | `string_view` lifetime and lookup pitfalls | Dangling from a temporary, `substr` vs `remove_prefix`, heterogeneous `map` lookup without allocations. | 30–45 min | [S05](#s05--string_view-tokenizer) | [`08_containers.cpp`](refreshers/08_containers.cpp) |
| [018](<practices/018 --- regex_log_parser>) | P2 | Regex log parser and `std::regex` traps | Anchoring, greedy vs lazy groups, `match_results` lifetime, compile-once cost, catastrophic backtracking. | 30–45 min | [S04](#s04--container-choice-lab), [S05](#s05--string_view-tokenizer) | — |
| [003](<practices/003 --- scope_guard>) | P2 | Scope guard | Run a function on scope exit; lambda capture, move-only callable, `noexcept` destructor. | 30–45 min | [S03](#s03--lambda-capture-matrix) | — |
| [004](<practices/004 --- safe_division_expected>) | P2 | Safe division API | `std::expected<double, Error>` (C++23) or `std::optional`; exception vs value-based errors. | 30–45 min | [S02](#s02--variant--optional-calculator), [S11](#s11--optional--variant--any-triage) | [`24_exceptions.cpp`](refreshers/24_exceptions.cpp) |
| [006](<practices/006 --- config_loader>) | P2 | Config loader | Parse a simple config file into a struct; exception boundaries, validation vs parsing. | 30–45 min | [S05](#s05--string_view-tokenizer) | [`12_modern_utilities.cpp`](refreshers/12_modern_utilities.cpp) |
| [021](<practices/021 --- plugin_system_interfaces>) | P2 | Plugin system with interfaces | `virtual` interface, ownership of plugin instances, factory discussion. | 40–60 min | [D08](#d08--pattern-re-derivation-observer-strategy-crtp), [D12](#d12--c-abi-symbol-visibility-versioning), [X07](#x07--dlopen-plugin-with-a-versioned-c-abi) | [`17_advanced_oop.cpp`](refreshers/17_advanced_oop.cpp), [`factory.cpp`](examples/factory.cpp) |
| [022](<practices/022 --- expression_evaluator>) | P2 | Expression evaluator | Parse `"3 + 4 * 2"`; separate parsing/evaluation, `std::variant` tokens, error strategy. | 45–60 min | [S02](#s02--variant--optional-calculator), [D13](#d13--expression-templates) | — |
| [005](<practices/005 --- minimal_unique_ptr>) | P3 | Minimal `unique_ptr` / `shared_ptr` | Ownership + control blocks; reimplementation usually low priority. | 45–60 min | [W10](#w10--newdelete-discipline), [S10](#s10--operator-set-for-a-value-type) | [`13_smart_pointers.cpp`](refreshers/13_smart_pointers.cpp) |
| [043](<practices/043 --- coroutine_mini_task>) | P3 | C++20 coroutine mini-task | Specialized; defer unless target roles emphasise coroutines/async runtimes. | 60+ min | [P01](#p01--coroutine-generator), [X09](#x09--async-composition) | [`15_async.cpp`](refreshers/15_async.cpp) |
| — | P1 | Types, sizes, and overflow | `static_assert` on `sizeof`/`numeric_limits`, endianness probe, checked arithmetic, signed-overflow UB. | 15–30 min | [W01](#w01--type-sizes-ranges-endianness-overflow), [S01](#s01--checked-arithmetic-utility) | [`00_basic_types.cpp`](refreshers/00_basic_types.cpp) |
| — | P1 | Const correctness | const/non-const `operator[]`, `mutable` caches, `constexpr` ctors, `const_cast` hazards. | 15–30 min | [W04](#w04--const-correctness) | [`02_storage_and_operators.cpp`](refreshers/02_storage_and_operators.cpp) |
| — | P1 | Compilation, linkage, ODR | `-E` output, `inline`/`static`/anonymous namespace, two-TU build, `nm` symbol check. | 30–45 min | [W11](#w11--compilation-model-preprocessor-tu-odr-inline), [D03](#d03--multi-tu-library-with-target-based-cmake) | [`05_compilation.cpp`](refreshers/05_compilation.cpp) |
| — | P2 | Ranges and lazy views | The same pipeline as a loop, as eager `transform`, and as `views`; timings, dangling-view traps, projections. | 30–45 min | [D05](#d05--ranges-lab) | [`32_ranges_views.cpp`](refreshers/32_ranges_views.cpp) |
| — | P2 | Exception guarantees | Strong/basic/nothrow; transactional `push`; a `Throwing` test type; `noexcept` boundaries. | 30–45 min | [S12](#s12--strong-exception-guarantee) | [`24_exceptions.cpp`](refreshers/24_exceptions.cpp) |
| — | P2 | Testing practice | Fixture + `TEST_P` + death test + gmock; property-based invariants; one seeded bug found by a fuzzer. | 30–45 min | [D11](#d11--googletest-and-gmock-retrofit), [P05](#p05--property-based-tests-and-a-fuzzer) | [`25_testing.cpp`](refreshers/25_testing.cpp) |

### C. Algorithms & data structures

| # | P | Exercise | Scope / senior signal | Time | Drills | Seed / reference |
|---|----|----------|----------------------|------|--------|------------------|
| [012](<practices/012 --- streaming_median>) | P1 | Streaming median | Two heaps, complexity tradeoffs, `priority_queue`. | 30–45 min | [S04](#s04--container-choice-lab) | — |
| [013](<practices/013 --- top_k_frequent>) | P1 | Top-K frequent elements | Heap vs `partial_sort`, complexity. | 30–45 min | [S04](#s04--container-choice-lab) | — |
| [014](<practices/014 --- generic_binary_search>) | P2 | Generic binary search (iterator-based) | Iterator categories, random-access vs forward constraints. | 30–45 min | [S06](#s06--iterators-and-iterator-categories) | — |
| [015](<practices/015 --- flatten_nested_vector>) | P2 | Flatten nested vector | `reserve` optimisation, move semantics, cache locality. | 30–45 min | [D14](#d14--cache-false-sharing-branches), [S04](#s04--container-choice-lab) | — |

### D. Suggested first pass

> **Bounded queue → LRU cache → TLV parser → RAII wrapper → thread pool → sanitizer
> debugging.**

Ordered starting point (six C++ exercises). Time-box each to **45–60 minutes**; keep
advanced topics (lock-free queues, custom async executors) for separate learning sessions. In
ladder numbers that is **024 → 008 → 030 → 002 → 025 → 037**.

### E. Follow-ups by target role

| Target role | Recommended follow-ups |
|-------------|------------------------|
| Systems / infrastructure | TCP framing, circuit breaker, rate limiter, TTL store, allocators. |
| Low-level C++ | Dynamic array, type erasure, atomic SPSC queue, memory/concurrency debugging. |
| Distributed systems | Consistent hashing, event processing, retries, timer scheduling. |

> **Note:** *Backup manifest diff* is P0 because it matches relevant experience, not because
> it is a common interview question.

## 5. Theory drills

The catalogue is interview-shaped, so it does not by itself guarantee that every refresher
chapter has been *retrieved* from memory. The 55 drills here close that gap: there is a
time-boxed drill for **every** chapter in [`refreshers/`](refreshers), so no theory topic is
left without something to build.

- **55 drills** over five blocks — W (14 × 15 min), S (12 × 30 min), D (14 × 45–60 min),
  X (10 × 60–90 min), P (5 × 90+ min) — ≈40 focused hours in total.
- **One row per Refreshers entry**: 35 numbered chapters plus `MFC/` and `_cpp_review.cpp`
  = 37 rows in the coverage matrix, so the mapping is exhaustive rather than sampled.
- Every drill runs the same five steps: recall from memory → build → **break** the invariant
  on purpose → explain aloud → write one productionisation line. A green build alone proves
  nothing.
- A **20-hour P0/P1 route** exists for weeks when the full ~40 hours will not fit.
- Everything here is C++ and standard-library only; platform chapters (POSIX, Win32, MFC)
  say so explicitly, and "Break" steps that would corrupt memory go behind a sanitizer build.

### How to practise — the fixation ladder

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

- **Close `refreshers` first**, then diff against it at the end. Differences are
  the actual study material.
- Every drill ends in **something that runs** — a `main` with assertions or a test.
- "Break" steps that would corrupt memory go behind a sanitizer build and a comment.
- One line per drill in a log file: date, drill ID, what surprised you, re-run date.
- Re-run the same drill **unaided at D+2 and D+7**. Fixation is spacing, not volume.

### Coverage matrix

`Status` is relative to the pre-existing catalogue: `covered` = [the catalogue](#4-the-catalogue)
already exercises it; `drill` = this file adds it; `P3 optional` = deliberately deferred.

#### Chapters 00–17

| Chapter | Topic | Drill(s) | Status |
|---------|-------|----------|--------|
| `00_basic_types.cpp` | integers, floats, chars, bool, `auto`/`decltype`, enums, sizes, sign, endianness | W01, W02, S01 | drill (was uncovered) |
| `01_conditionals_and_loops.cpp` | if/switch, init-statements, loops, range-for, `goto` | W03 | drill (was uncovered) |
| `02_storage_and_operators.cpp` | storage classes, operators, const correctness, casting, `constexpr` | W04, W05, W06, S10 | drill (was partial) |
| `03_functions.cpp` | overloads, default args, lambdas/IIFE, `constexpr` functions, fn pointers | W07, W08, S03, D06 | drill (was uncovered) |
| `04_pointer_basics.cpp` | pointers, references, `nullptr`, arithmetic, stack/heap, `new`/`delete`, alignment | W09, W10, X01 | drill + covered (RAII wrapper) |
| `05_compilation.cpp` | preprocessor, translation units, ODR, linkage, headers | W11, D03 | drill (was uncovered) |
| `06_includes_and_namespaces.cpp` | include guards, circular deps, namespaces, ADL | W12 | drill (was uncovered) |
| `07_value_categories.cpp` | lvalue/prvalue/xvalue, materialisation, elision | S08, D02 | covered (B: move semantics) |
| `08_containers.cpp` | STL containers, iterators, algorithms, `string`/`string_view` | S04, S05, S06, D01 | covered (LRU, TTL) + drill |
| `09_move_and_copyelision.cpp` | Rule of Five, forwarding, RVO/NRVO | S08, D01, D02 | covered |
| `10_modern_cpp.cpp` | structured bindings, modules, coroutines, `<=>` | W13, P01 | drill (was partial) |
| `11_templates.cpp` | function/class templates, specialisation, variadics, SFINAE, CRTP | D07, D08 | covered (B) + drill |
| `12_modern_utilities.cpp` | `optional`, `variant`, `function`, `bind`, `static_assert`, `using` | W14, S02, S11 | drill (was partial) |
| `13_smart_pointers.cpp` | unique/shared/weak, custom deleters, cycles | S08, §4 table B rows | covered |
| `14_threads.cpp` | thread lifecycle, mutex, condition variables, atomics, deadlock | X08, §4 table A rows | covered |
| `15_async.cpp` | `async`, `future`, `promise`, `packaged_task`, `shared_future` | X09 | drill (was partial) |
| `16_classes.cpp` | ctors/dtors, Rule of Five, `this`, inheritance, polymorphism, RAII | S09, D09 | drill (was partial) |
| `17_advanced_oop.cpp` | diamond inheritance, friends, nested classes, CRTP, type erasure, PIMPL, NVI | D08, D09 | covered (plugin) + drill |

#### Chapters 18–34 and extras

| Chapter | Topic | Drill(s) | Status |
|---------|-------|----------|--------|
| `18_solid.cpp` | SRP, OCP, LSP, ISP, DIP | D10, §4 table B | covered |
| `19_posix_apis.cpp` | process info, filesystem, low-level I/O, time, env, `sysconf` | X01, X03, X10 | drill (was uncovered) |
| `20_windows_apis.cpp` | Win32, registry, services, virtual memory | X10, P04 | drill — P3 unless the target is Windows |
| `21_system_calls.cpp` | `fork`/`exec`, file descriptors, `mmap`, signals | X02, X03, X04 | drill (was uncovered) |
| `22_network_ipc.cpp` | TCP/UDP sockets, pipes, shared memory, queues, semaphores | X05, X06 | covered (TCP framing) + drill |
| `23_advanced_templates.cpp` | expression templates, lazy evaluation | D13 | drill (was uncovered) |
| `24_exceptions.cpp` | exception types, unwinding, guarantees, when not to throw | S07, S12 | covered (safe division) + drill |
| `25_testing.cpp` | unit, mock, property-based, fuzz, integration, perf, MT tests | D11, P05 | drill (was partial) |
| `26_design_patterns.cpp` | 17 GoF patterns | D08, §4 table A | covered (2 of 17) + drill |
| `27_perf_optimization.cpp` | API/ABI versioning, style, secure coding, DI, testability, refactoring | D04, D10 | drill (was tangential) |
| `28_ffi_and_good_practices.cpp` | ABI, C ABI, header-only vs compiled, versioning, linkers, FFI | D09, D12, X07 | drill (was uncovered) |
| `29_low_level.cpp` | branch prediction, caches, false sharing, ordering, allocators | D14, P02 | drill (was partial) |
| `30_build_systems_cmake.cpp` | CMake, build types, sanitizers, LTO, packages, cross-compile | D03, D04, P03 | drill (was uncovered) |
| `31_advanced_concurrency.cpp` | atomics, memory ordering, lock-free structures, thread pools, `jthread` | X08, §4 table A rows | covered |
| `32_ranges_views.cpp` | ranges, views, pipelines, projections, constraints | D05 | drill (was uncovered) |
| `33_allocators_memory.cpp` | allocator interface, pool/arena, PMR, alignment | P02, §4 table A row | covered |
| `34_type_traits_metaprogramming.cpp` | traits, SFINAE, `constexpr`, concepts, TMP | W14, D06, D07 | covered (partial) + drill |
| `MFC/` | Win32/MFC GUI stack (21 files) | P04 | P3 optional |
| `_cpp_review.cpp` | ownership/concurrency/perf question bank | S08, D01, X08 | covered (README §6a–6c) |

**Coverage check:** 35 numbered chapters + `MFC/` + `_cpp_review.cpp` = 37 entries,
37 rows above. No chapter is left without an exercise.

### Block overview

One table for the five blocks: how long a drill in it takes, how many there are, what they
add up to, and what the block is for.

| Block | Length | Drills | Total | Use it for |
|-------|--------|--------|-------|------------|
| **W** warm-up | 15 min | 14 (W01–W14) | 3.5 h | Single-rule recall: types, enums, constness, casts, overloads, linkage, `static_assert`. |
| **S** standard | 30 min | 12 (S01–S12) | 6 h | One small utility built and tested: checked math, tokenizer, Rule-of-Five audit, exception guarantees. |
| **D** deep | 45–60 min | 14 (D01–D14) | ~13 h | Two chapters combined: vector-lite, CMake targets, ranges, concepts, PIMPL/ABI, cache effects. |
| **X** systems | 60–90 min | 10 (X01–X10) | ~12 h | POSIX/`fork`/`mmap`/signals, IPC, TCP framing, `dlopen`, TSan, futures. |
| **P** peripheral | 90+ min | 5 (P01–P05) | ~7.5 h | Coroutines, allocators, package managers, Win32/MFC, fuzzing. |

Full coverage ≈ **40 focused hours**. The [`20-hour route`](#20-hour-route-p0p1-only) below
covers the highest-signal half.


### W — Warm-up blocks (15 minutes)

#### W01 · Type sizes, ranges, endianness, overflow
*[`00_basic_types.cpp`](refreshers/00_basic_types.cpp) · 15 min*

- **Build:** a `main` that `static_assert`s `sizeof` and `std::numeric_limits`
  boundaries for every fundamental type plus `int8_t`…`int64_t`; prints the machine's
  endianness by `std::memcpy`-ing `0x12345678` into `unsigned char[4]`; implements
  `uint32_t wrap_add(uint32_t, uint32_t)`.
- **Break:** signed `int` overflow and unsigned wraparound under
  `-fsanitize=undefined`; `int x{3.14}` (compile error) versus `int x(3.14)`.
- **Explain:** why `char` is one byte *by definition*, why signed overflow is UB but
  unsigned wraps, which of these sizes are platform-dependent.
- **Done when:** four `static_assert`s pass and you can narrate the UBSan report.

#### W02 · `enum class`, underlying types, bit flags
*[`00_basic_types.cpp`](refreshers/00_basic_types.cpp) · 15 min*

- **Build:** `enum class Permission : std::uint8_t` with `constexpr` `operator|`, `&`,
  `has_flag(p, f)` and a `to_string` over a constexpr array; print `sizeof` for both a
  scoped and an unscoped enum.
- **Break:** implicit conversion from an unscoped enum to `int`; comparing two different
  `enum class` values (compile error) — record the message.
- **Explain:** scoping, underlying-type control, why the implicit conversion is banned,
  how helper operators keep flags type-safe.
- **Done when:** a permission set prints `READ|WRITE` and only `READ|WRITE`.

#### W03 · Control flow, and turning `goto` into structure
*[`01_conditionals_and_loops.cpp`](refreshers/01_conditionals_and_loops.cpp) · 15 min*

- **Build:** `days_in_month(year, month)` as a `switch` with a C++17 init-statement;
  the same triple-nested-loop break written three ways (`goto`, flag, lambda with
  `return`); a `do { } while` input-validation loop.
- **Break:** reproduce the `val & 1 == 0` precedence bug, then fix it with parentheses;
  `goto` jumping over an initialisation (compile error).
- **Explain:** `switch` fall-through, why init-statement scope is tighter, why the
  lambda form reads better than the flag.
- **Done when:** the precedence bug is shown broken *and* fixed in the same file.

#### W04 · Const correctness
*[`02_storage_and_operators.cpp`](refreshers/02_storage_and_operators.cpp) · 15 min*

- **Build:** a small class with both `operator[]` overloads (const and non-const),
  a `const` method that updates a `mutable` hit-counter, and a `constexpr` constructor
  used to make a `constexpr` object.
- **Break:** call a non-const member on a `const` object; `const_cast` the constness off
  a genuinely `const` object and show the optimiser disagreeing with you.
- **Explain:** logical versus bitwise constness; the two legitimate uses of `mutable`
  (caching, `std::mutex`); why `const` is a thread-safety *prerequisite*.
- **Done when:** the two overloads are proven to be selected by constness (print a tag).

#### W05 · Storage classes and linkage across two translation units
*[`02_storage_and_operators.cpp`](refreshers/02_storage_and_operators.cpp) · 15 min*

- **Build:** `lib.cpp` + `main.cpp` with one `extern` global, one `static` global, one
  anonymous-namespace function, one `inline` variable (C++17), one `thread_local`
  counter; build both together with `-std=c++20`.
- **Break:** define the same non-`inline` global in both TUs (multiple definition); move
  a `static` object to external linkage and watch the clash; inspect both with
  `nm -C lib.o main.o`.
- **Explain:** internal vs external linkage, the ODR, why `inline` variables exist.
- **Done when:** `nm` output shows lower-case `t`/`d` for the internal symbols and
  upper-case `T`/`D` for the external ones.

#### W06 · The cast taxonomy
*[`02_storage_and_operators.cpp`](refreshers/02_storage_and_operators.cpp) · 15 min*

- **Build:** `checked_narrow<T>(long long)` using `static_cast` plus a range test
  returning `std::optional<T>`; a polymorphic base/derived pair with `dynamic_cast` to
  both pointer and reference; `std::bit_cast<float>(uint32_t)`; one commented
  `const_cast` shim for a legacy `char*` API.
- **Break:** unchecked `static_cast` downcast to the wrong type (silent UB), then the same
  with `dynamic_cast` returning `nullptr` — contrast the outcomes.
- **Explain:** which cast can fail at runtime and how failure is reported; why
  `reinterpret_cast` is not a type-punning tool in C++20.
- **Done when:** a comment table lists all five casts with a "checked when?" column.

#### W07 · Overload resolution
*[`03_functions.cpp`](refreshers/03_functions.cpp) · 15 min*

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

#### W08 · Default arguments vs `std::optional`
*[`03_functions.cpp`](refreshers/03_functions.cpp) · 15 min*

- **Build:** `connect(host, port = 5432, timeout = 1000ms)` and a second form
  `connect(host, Config)` where `Config` holds `std::optional` fields; call both forms
  from one call site.
- **Break:** skip a middle default (compile error); provoke an ambiguity by combining
  defaults with an overload.
- **Explain:** when defaults obstruct API evolution (you cannot change or reorder them),
  when an options struct is the better signature.
- **Done when:** you have written down which shape you would ship, and why.

#### W09 · Pointers, references, constness, `nullptr`
*[`04_pointer_basics.cpp`](refreshers/04_pointer_basics.cpp) · 15 min*

- **Build:** `const int*`, `int* const`, `const int* const` on three lines with a comment
  each; an overload pair `f(int)` / `f(int*)` called with `0`, `NULL` and `nullptr`;
  pointer arithmetic over an array; a `(ptr, size)` pass-through.
- **Break:** dereference `nullptr` under ASan/UBSan; subtract two pointers into different
  arrays and see UBSan complain.
- **Explain:** a reference-vs-pointer decision table (may it be null? must it be
  reseatable? is arithmetic meaningful?).
- **Done when:** each of the three pointer-constness lines is explained in one sentence.

#### W10 · `new`/`delete` discipline
*[`04_pointer_basics.cpp`](refreshers/04_pointer_basics.cpp) · 15 min*

- **Build:** `new int` / `delete`, `new int[n]` / `delete[]`, `std::make_unique<int[]>(n)`,
  then an RAII wrapper that replaces all of the raw forms.
- **Break:** mismatched `delete` on a `new[]` allocation, and a double delete — both
  under ASan, keeping the exact diagnostics.
- **Explain:** why `malloc`/`free` skip constructors and destructors; why placement `new`
  plus an explicit destructor call is how allocators and `optional` work.
- **Done when:** three ASan diagnostics are captured and each is explained in a comment.

#### W11 · Compilation model: preprocessor, TU, ODR, `inline`
*[`05_compilation.cpp`](refreshers/05_compilation.cpp) · 15 min*

- **Build:** a three-file project (`util.h`, `util.cpp`, `main.cpp`); save the `-E`
  output; a macro with a side-effecting argument expanded by hand next to the compiler's
  expansion; both an include guard and `#pragma once`.
- **Break:** define a non-`inline` function in a header included by two TUs (multiple
  definition), fix it with `inline`; then change a macro that alters a struct layout and
  `diff` the `-E` output.
- **Explain:** the four translation phases, why templates live in headers, what the linker
  actually resolves versus what the compiler resolved.
- **Done when:** the `-E` diff is kept and each phase is explained in one paragraph.

#### W12 · Includes, namespaces, ADL
*[`06_includes_and_namespaces.cpp`](refreshers/06_includes_and_namespaces.cpp) · 15 min*

- **Build:** two namespaces each declaring `struct Widget`; an ADL-driven `operator<<`
  and a `swap` found without qualification; an anonymous namespace for internal linkage;
  inline namespaces `v1`/`v2` selected by one `using` alias.
- **Break:** create a circular include (`a.h` ↔ `b.h`) and break it with a forward
  declaration; demonstrate a name collision caused by `using namespace` inside a header.
- **Explain:** ADL's lookup rules, why `using namespace` is banned in headers, what a
  forward declaration does and does not let you do.
- **Done when:** an ASCII comment shows the include graph before and after the fix.

#### W13 · Structured bindings and `<=>`
*[`10_modern_cpp.cpp`](refreshers/10_modern_cpp.cpp) · 15 min*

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

#### W14 · `static_assert`, traits, detection idiom
*[`12_modern_utilities.cpp`](refreshers/12_modern_utilities.cpp) ·
[`34_type_traits_metaprogramming.cpp`](refreshers/34_type_traits_metaprogramming.cpp) ·
15 min*

- **Build:** your own `is_same_v`-equivalent; `static_assert` on
  `std::is_nothrow_move_constructible_v` and `std::is_trivially_copyable_v` for two
  types; a `has_size_v` detector built on `std::void_t`.
- **Break:** write an intentionally failing `static_assert` (leave it commented out) and
  record the compiler's message verbatim.
- **Explain:** why these checks belong at compile time rather than in a unit test, and
  what "not a complete type" errors usually mean.
- **Done when:** three assertions pass and one compile error is quoted in a comment.

### S — Standard blocks (30 minutes)

#### S01 · Checked arithmetic utility
*[`00_basic_types.cpp`](refreshers/00_basic_types.cpp) · 30 min*

- **Build:** `std::optional<std::int64_t> checked_add/sub/mul(std::int64_t, std::int64_t)`
  plus a table-driven `main` (or GoogleTest) covering `INT64_MAX`, `INT64_MIN` and the
  zero/negative edge cases.
- **Break:** implement one operation naively first and let UBSan trip on overflow, then
  harden it with a pre-check in the wider type.
- **Explain:** why signed overflow cannot be detected *after* the fact, and which
  `<cstdint>`/`<limits>` tools make the check portable.
- **Done when:** every row of the boundary table passes and no UBSan report remains.

#### S02 · `variant` + `optional` calculator
*[`12_modern_utilities.cpp`](refreshers/12_modern_utilities.cpp) · 30 min*

- **Build:** a token type `std::variant<int, char, std::monostate>`, a small
  shunting-yard or recursive-descent evaluator, `std::optional<double>` for division, and
  `std::visit` driven by the usual `overloaded` helper.
- **Break:** `std::get<int>` on the wrong alternative (`std::bad_variant_access`), then
  the same access with `std::get_if`; visit a `valueless_by_exception` variant if you can
  construct one.
- **Explain:** variant versus inheritance for a closed set of alternatives; what
  `monostate` buys you.
- **Done when:** `"3 + 4 * 2"` evaluates to `11` and `1/0` yields `std::nullopt`.

#### S03 · Lambda capture matrix
*[`03_functions.cpp`](refreshers/03_functions.cpp) · 30 min*

- **Build:** one file proving what each form does: `[=]`, `[&]`, init-capture
  `[n = 0]() mutable`, move-capture of a `std::unique_ptr`, a generic
  `[](practices/auto&&)` lambda, and an IIFE used to build a `const` lookup table.
- **Break:** capture a local by reference in a lambda that outlives the local
  (dangling — catch with ASan); show a `mutable` lambda keeping its own counter across
  calls, and contrast with `std::function` copies losing that state.
- **Explain:** the capture default pitfalls (`[=]` still captures `this` by pointer, and
  in C++20 members only via `[=]` are deprecated in favour of `[this]`/`[*this]`).
- **Done when:** a printed matrix of observed values matches your predictions exactly.

#### S04 · Container-choice lab
*[`08_containers.cpp`](refreshers/08_containers.cpp) · 30 min*

- **Build:** one workload (insert at front, insert in the middle, find, erase) run
  against `std::vector`, `std::deque`, `std::list`, `std::map`, `std::unordered_map`;
  emit a table of measured microseconds plus the theoretical complexity of each cell.
- **Break:** invalidate a `vector` iterator by pushing past capacity, then show `reserve`
  preventing it; erase during iteration and fix with the `it = c.erase(it)` idiom.
- **Explain:** the "default to `vector`" argument, and the three cases that justify a
  different container.
- **Done when:** a measured table exists and each row has a one-sentence verdict.

#### S05 · `string_view` tokenizer
*[`08_containers.cpp`](refreshers/08_containers.cpp) · 30 min*

- **Build:** `std::vector<std::string_view> split(std::string_view, char)` that allocates
  nothing per token, plus a whitespace-trimming variant and an empty-token policy you
  state explicitly.
- **Break:** return a `string_view` into a temporary `std::string` and use it — dangling;
  catch it with ASan and note where it was detected.
- **Explain:** ownership rules for views, when a parameter should be `string_view` versus
  `const std::string&`, and the null-termination trap.
- **Done when:** the tokenizer works and you have a demonstrated (then removed) dangle.

#### S06 · Iterators and iterator categories
*[`08_containers.cpp`](refreshers/08_containers.cpp) · 30 min*

- **Build:** a forward iterator over a fixed array with the required `value_type` /
  `difference_type` / `iterator_category` typedefs; run `std::find` and `std::count`
  (accepted), then `std::sort` (should fail to compile); add `operator+`, `operator-`,
  `operator[]` to reach random-access and watch `std::sort` accept it.
- **Break:** delete the typedefs and read the error; then provide the C++20
  `iterator_concept` and use `std::ranges::sort`.
- **Explain:** which algorithm needs which category, and how ranges concepts encode it.
- **Done when:** both error messages (before/after) are captured in comments.

#### S07 · Error-model ADR
*[`24_exceptions.cpp`](refreshers/24_exceptions.cpp) · 30 min*

- **Build:** `divide(a, b)` in three flavours — throws, `std::optional<double>`, and a
  `Result<T, E>`-style struct; run 1M failing calls through each and time them.
- **Break:** document (do not execute) what happens when an exception crosses an
  `extern "C"` boundary; try to compile a `noexcept` function that throws and run it.
- **Explain:** which flavour belongs in a hot path, in a public API, and at a `noexcept`
  boundary; the cost of exceptions when nothing is thrown.
- **Done when:** a ten-line ADR exists, quoting your own measured numbers.

#### S08 · Rule-of-Five audit
*[`09_move_and_copyelision.cpp`](refreshers/09_move_and_copyelision.cpp) ·
[`07_value_categories.cpp`](refreshers/07_value_categories.cpp) · 30 min*

- **Build:** a raw-buffer class starting with only a destructor; add copy ctor, copy
  assignment, move ctor, move assignment; make assignment self-safe; print moved-from
  state after each operation.
- **Break:** rely on the implicitly generated copy after adding a destructor (double free
  under ASan), then choose deliberately between `= default` and `= delete`.
- **Explain:** why declaring a destructor suppresses implicit moves; what "valid but
  unspecified state" permits you to assume.
- **Done when:** self-assignment and post-move tests pass under ASan.

#### S09 · Inheritance, slicing, `override`/`final`
*[`16_classes.cpp`](refreshers/16_classes.cpp) · 30 min*

- **Build:** `Shape` with a virtual destructor and a pure virtual `area()`, two derived
  classes, a `std::vector<std::unique_ptr<Shape>>`; add `override` everywhere and `final`
  to one class; construct one derived object in a `constexpr` context if it qualifies.
- **Break:** pass a derived object by value to a `Shape` parameter (slicing — wrong
  `area()`), then fix with `const Shape&`; delete a derived through a non-virtual base
  destructor and watch ASan report the leak.
- **Explain:** vtable/vptr in one paragraph; why `override` is not decoration.
- **Done when:** both the slicing and the destructor bug are reproduced, then fixed.

#### S10 · Operator set for a value type
*[`02_storage_and_operators.cpp`](refreshers/02_storage_and_operators.cpp) · 30 min*

- **Build:** a `Money` type (or `Vec2`) with `+`, `+=`, unary `-`, `operator<=>`, a
  hidden-friend `operator<<`, and `explicit operator bool`; compile with `-Wconversion`.
- **Break:** make the converting constructor implicit and show an accidental
  `int` → `Money` conversion; measure prefix vs postfix `++` with a copy-counting type.
- **Explain:** why `operator<<` is a non-member friend, why prefix is cheaper, when
  `explicit` belongs on a conversion operator.
- **Done when:** no narrowing warnings remain and the copy counts are explained.

#### S11 · `optional` / `variant` / `any` triage
*[`12_modern_utilities.cpp`](refreshers/12_modern_utilities.cpp) · 30 min*

- **Build:** model one config value (`"port"`) with each of the three; a
  `std::vector<std::any>` printer; a `variant`-based config map with `std::visit`.
- **Break:** `std::any_cast` to the wrong type (`std::bad_any_cast`); call `type()` on an
  empty `any`; `optional<T>::value()` on `nullopt`.
- **Explain:** when `any` signals a design smell, and closed-set (`variant`) versus
  open-set (`any`) modelling.
- **Done when:** a three-column decision table tells you which to reach for first.

#### S12 · Strong exception guarantee
*[`24_exceptions.cpp`](refreshers/24_exceptions.cpp) · 30 min*

- **Build:** a fixed-capacity `Stack<T>` whose `push` constructs into a temporary and
  commits by `swap`; a `Throwing` test type that throws on its Nth copy; an invariant
  checker you call after every operation.
- **Break:** write a naive `push` that increments the size before constructing (invariant
  broken after a throw), and prove it with the invariant checker.
- **Explain:** the three guarantees, and which standard operations provide which (e.g.
  `vector::push_back` strong, `vector::insert` range strong only with nothrow move).
- **Done when:** the invariant check passes after an injected throw.

### D — Deep blocks (45–60 minutes)

#### D01 · Vector-lite
*[`09_move_and_copyelision.cpp`](refreshers/09_move_and_copyelision.cpp) ·
[`08_containers.cpp`](refreshers/08_containers.cpp) · 60 min*

- **Build:** `size/capacity/reserve/push_back/emplace_back/clear/begin/end`, doubling
  growth, `noexcept` move ctor/assignment, correct destruction of elements.
- **Break:** reallocate with a copy-only element type that throws mid-way and show the
  strong guarantee holding; then make the move ctor `noexcept(false)` and re-measure
  whether reallocation copies instead of moves.
- **Explain:** growth-factor tradeoffs, why `emplace_back` is not automatically better,
  and the full iterator-invalidation table for the operations you implemented.
- **Done when:** it works with `std::unique_ptr<int>` as the element type.

#### D02 · Perfect forwarding factory
*[`09_move_and_copyelision.cpp`](refreshers/09_move_and_copyelision.cpp) ·
[`07_value_categories.cpp`](refreshers/07_value_categories.cpp) · 45 min*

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

#### D03 · Multi-TU library with target-based CMake
*[`05_compilation.cpp`](refreshers/05_compilation.cpp) ·
[`30_build_systems_cmake.cpp`](refreshers/30_build_systems_cmake.cpp) · 60 min*

- **Build:** `include/`, `src/`, `app/`, `tests/`; a target-based `CMakeLists.txt` with
  PUBLIC/PRIVATE/INTERFACE include directories, per-target warnings, and both a static and
  a shared build of the same library.
- **Break:** use `include_directories` with a hardcoded path and show it breaking on
  install; add `file(GLOB)` and show a newly added source being silently ignored.
- **Explain:** PUBLIC vs PRIVATE vs INTERFACE, what `install(EXPORT)` +
  `find_package` fix, and why consumers must not inherit your warnings.
- **Done when:** `nm -C` / `ldd` output shows exactly the symbols you intended to export.

#### D04 · Build matrix and its tradeoffs
*[`30_build_systems_cmake.cpp`](refreshers/30_build_systems_cmake.cpp) ·
[`27_perf_optimization.cpp`](refreshers/27_perf_optimization.cpp) · 60 min*

- **Build:** CMake presets for `debug`, `release`, `release + ASan/UBSan`,
  `release + LTO`; one small benchmark binary; record runtime and binary size for each.
- **Break:** link an object built with `NDEBUG` against one built without, and explain the
  ODR/inline-function hazard that produces.
- **Explain:** when LTO pays off, why sanitizer builds are ~2× slower, why `-O2` and
  `-O3` differ on some loops.
- **Done when:** a four-row table with real numbers and a one-line interpretation each.

#### D05 · Ranges lab
*[`32_ranges_views.cpp`](refreshers/32_ranges_views.cpp) · 45 min*

- **Build:** the same pipeline (`filter` → `transform` → `take`) as (a) a hand-written
  loop, (b) eager `std::transform` into a temporary vector, (c) `std::views`; benchmark
  all three over 1M elements; then `std::ranges::sort` with a projection.
- **Break:** build a view over a temporary container (dangling); build a view, mutate the
  underlying container, then iterate the view.
- **Explain:** laziness, why a pipeline is single-pass for input ranges only, and what
  changes when the view caches `begin()`.
- **Done when:** three timings are recorded plus a paragraph on when laziness *costs* you.

#### D06 · `constexpr` unit system
*[`34_type_traits_metaprogramming.cpp`](refreshers/34_type_traits_metaprogramming.cpp) ·
[`03_functions.cpp`](refreshers/03_functions.cpp) · 45 min*

- **Build:** `Unit<M, S>` with `constexpr` addition (same dimensions only), `*` and `/` that
  add/subtract exponents, so `Meters / Seconds` *is* `MetersPerSecond`; a variable template
  alias; `static_assert` on a computed value at compile time.
- **Break:** `meters + seconds` must fail to compile — record the message; call a
  non-`constexpr` function inside a `constexpr` context.
- **Explain:** why `constexpr` functions replaced most recursive template metaprogramming
  here, and what "immediate function" adds in C++20.
- **Done when:** three `static_assert`s pass and the dimension error is quoted.

#### D07 · SFINAE → concepts
*[`11_templates.cpp`](refreshers/11_templates.cpp) ·
[`34_type_traits_metaprogramming.cpp`](refreshers/34_type_traits_metaprogramming.cpp) ·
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

#### D08 · Pattern re-derivation (Observer, Strategy, CRTP)
*[`26_design_patterns.cpp`](refreshers/26_design_patterns.cpp) ·
[`17_advanced_oop.cpp`](refreshers/17_advanced_oop.cpp) · 60 min*

- **Build:** an Observer with `std::weak_ptr` observers that unregister on expiry; a
  Strategy-based sorter selecting the comparator at runtime; a CRTP `ObjectCounter` mixin.
  Then close the file and rewrite Observer from a blank page in 25 minutes.
- **Break:** hold `shared_ptr` on both sides of the Observer relationship (cycle → leak,
  confirm with ASan) and fix it with `weak_ptr` + `lock()`.
- **Explain:** which of the 17 patterns you would refuse to implement at work and why;
  what CRTP buys over virtual dispatch.
- **Done when:** the unaided second Observer compiles and passes the same test.

#### D09 · PIMPL, NVI, and a stable interface
*[`17_advanced_oop.cpp`](refreshers/17_advanced_oop.cpp) ·
[`28_ffi_and_good_practices.cpp`](refreshers/28_ffi_and_good_practices.cpp) · 60 min*

- **Build:** a public header with `class Impl;` and `std::unique_ptr<Impl>`; an NVI base
  (`public` non-virtual `run()` calling a private/protected virtual `do_run()`); one
  `final` derived class. Then add a member to `Impl` and rebuild only the `.cpp`.
- **Break:** omit the out-of-line destructor (incomplete-type error) and read the message;
  copy the PIMPL class (double free) and then `= delete` the copies.
- **Explain:** what PIMPL buys for ABI stability and compile time, and what it costs per
  object; where NVI fits with `final`.
- **Done when:** the public header is byte-identical while `Impl` grew a member.

#### D10 · Refactor by SRP and DIP
*[`18_solid.cpp`](refreshers/18_solid.cpp) ·
[`27_perf_optimization.cpp`](refreshers/27_perf_optimization.cpp) · 60 min*

- **Build:** start from a monolithic `process(std::vector<std::string>)` that parses,
  validates, computes and logs; write tests that pin the observable behaviour *first*;
  extract interfaces for each responsibility; inject them behind a factory.
- **Break:** do one refactor step *without* tests and introduce a silent behaviour change
  (e.g. trim order in the parser); show which test would have caught it.
- **Explain:** which principle each extraction served, and where dependency injection
  stops paying for itself.
- **Done when:** before/after test suites are identical and green with no test edits.

#### D11 · GoogleTest and gmock retrofit
*[`25_testing.cpp`](refreshers/25_testing.cpp) · 45 min*

- **Build:** take any earlier drill and add a fixture, a `TEST_P` parameterised suite, one
  death test (or `EXPECT_THROW`), and one gmock-based collaborator; wire it into `ctest`.
- **Break:** write a test that passes for the wrong reason (asserting on a default value),
  then fix it so it fails first and passes after the fix.
- **Explain:** Arrange–Act–Assert, why a green test proves little without a red step, and
  what a death test can and cannot verify.
- **Done when:** `ctest` runs the suite and you have one demonstrated red→green cycle.

#### D12 · C ABI, symbol visibility, versioning
*[`28_ffi_and_good_practices.cpp`](refreshers/28_ffi_and_good_practices.cpp) · 60 min*

- **Build:** an `extern "C"` create/destroy/handle API over a C++ class; build with
  `-fvisibility=hidden` and export only the API; add `get_version_major()`; guard the
  header with `#ifdef __cplusplus`.
- **Break:** add a field in the middle of a struct passed across the boundary, rebuild only
  the library, and show the layout break; fix it with a versioned struct carrying
  `struct_size`.
- **Explain:** why `std::string`, exceptions and RTTI must not cross a C boundary, and what
  name mangling does to your symbol names.
- **Done when:** the versioned-struct demo works with "old caller, new library".

#### D13 · Expression templates
*[`23_advanced_templates.cpp`](refreshers/23_advanced_templates.cpp) · 60 min*

- **Build:** a `Vec` with `operator[]`, plus `VecBinaryOp` / `VecScalarOp` expression nodes
  that only evaluate in `operator=`; count element-wise passes.
- **Break:** store the child expression **by value** instead of `const&` — the temporaries
  are copied and results go wrong; explain exactly why.
- **Explain:** why Eigen/Blaze build on this, and what it costs in debuggability and compile
  time.
- **Done when:** the pass counter shows 1 pass for the expression version and N for the
  naive chained version.

#### D14 · Cache, false sharing, branches
*[`29_low_level.cpp`](refreshers/29_low_level.cpp) · 60 min*

- **Build:** an AoS vs SoA loop over 1M elements; two counters in two threads, once as
  adjacent `int`s and once `alignas(64)`; a sum loop over a sorted vs a shuffled array.
- **Break:** remove the padding from the two counters and re-measure the multithreaded
  time — quantify the false-sharing penalty, then restore it.
- **Explain:** cache-line size, what the hardware prefetcher needs to work, and the cost of
  a mispredicted branch versus a cache miss.
- **Done when:** three before/after measurements exist, each with a one-line cause.

### X — Systems blocks (60–90 minutes)

#### X01 · POSIX fd RAII
*[`19_posix_apis.cpp`](refreshers/19_posix_apis.cpp) · 60 min*

- **Build:** a move-only `UniqueFd` with `-1` sentinel handling, `std::system_error` on
  failure, and `O_CLOEXEC`; write a temp file and read it back only through the wrapper.
- **Break:** forget one `close` (find the leak with `lsof`/`/proc/<pid>/fd`), then
  double-close and observe `EBADF`.
- **Explain:** fd vs `FILE*` vs `std::fstream`; why `O_CLOEXEC` matters once `fork`/`exec`
  is in play.
- **Done when:** the round-trip works and `lsof` shows no fd growth in a 1000-iteration
  loop.

#### X02 · `fork`/`exec` mini-shell
*[`21_system_calls.cpp`](refreshers/21_system_calls.cpp) · 75 min*

- **Build:** a read–tokenise–`fork` loop: child calls `execvp`, parent `waitpid`s and
  reports `WIFEXITED`/`WEXITSTATUS`; support a `cd` builtin that must therefore run in the
  parent.
- **Break:** skip `waitpid` and show the zombie in `ps`; make `execvp` fail without calling
  `_exit` and watch the child run the parent's loop again.
- **Explain:** why the child must `_exit` on exec failure, why `execvp` takes an argv array,
  and where the fd table is inherited.
- **Done when:** `false` reports exit code 1, `ls` works, an unknown command reports cleanly
  and `ps` shows no zombies.

#### X03 · `mmap` versus `read()`
*[`21_system_calls.cpp`](refreshers/21_system_calls.cpp) ·
[`19_posix_apis.cpp`](refreshers/19_posix_apis.cpp) · 75 min*

- **Build:** generate a 100 MB file, then checksum it twice — once with `read()` into a
  heap buffer, once with `mmap` over the file and a plain pointer walk; time both.
- **Break:** `munmap` before the walk (SIGSEGV); map `PROT_READ` and try to write; change
  the file through `mmap` and forget `msync`/`MAP_SHARED`.
- **Explain:** who takes the page faults, when `mmap` wins (random access, large files,
  zero-copy sharing), when it loses (small files, write-heavy, portability).
- **Done when:** two timings plus a stated crossover point.

#### X04 · Signals, properly
*[`21_system_calls.cpp`](refreshers/21_system_calls.cpp) · 75 min*

- **Build:** `sigaction` with `SA_SIGINFO` for `SIGINT`, and a `SIGCHLD` handler that reaps
  in a `waitpid(-1, &st, WNOHANG)` loop; a `volatile sig_atomic_t` (or `std::atomic_flag`)
  shutdown flag polled by the main loop.
- **Break:** call `std::cout`/`malloc` inside the handler and document why it is unsafe;
  drop `SA_RESTART` and observe `EINTR` from a blocking read.
- **Explain:** async-signal-safety, why the `WNOHANG` reap loop exists, and the
  difference between `signal()` and `sigaction()`.
- **Done when:** five short-lived children leave no zombies and the read path handles
  `EINTR`.

#### X05 · IPC menu
*[`22_network_ipc.cpp`](refreshers/22_network_ipc.cpp) · 90 min*

- **Build:** a working pair for each of: anonymous `pipe`, `FIFO`, `shm_open` + `mmap`,
  POSIX message queue (`mq_open`), and a named semaphore; then a comparison table
  (data type, direction, persistence, synchronisation primitive).
- **Break:** read from an empty pipe without `O_NONBLOCK` (blocks forever); race two
  writers on shared memory with no semaphore and see the lost update.
- **Explain:** which mechanism you would pick for a log shipper, and which for a
  cross-process request queue.
- **Done when:** five pairs work and the decision table is filled in by you.

#### X06 · Length-prefixed TCP with framing
*[`22_network_ipc.cpp`](refreshers/22_network_ipc.cpp) · 90 min*

- **Build:** 4-byte big-endian length prefix, `send_all`/`recv_all` loops that handle
  partial I/O and `EINTR`, `poll()` with a timeout, clean shutdown; a client that sends
  three messages.
- **Break:** assume `recv` returns a whole message (it does not), then send a length prefix
  claiming 4 GB and make sure the receiver rejects it without allocating.
- **Explain:** streams versus messages, why `MSG_WAITALL` is not a framing fix, how
  endianness and struct layout leak into wire formats.
- **Done when:** frames survive a client that deliberately `send`s 1 byte at a time.

#### X07 · `dlopen` plugin with a versioned C ABI
*[`28_ffi_and_good_practices.cpp`](refreshers/28_ffi_and_good_practices.cpp) · 90 min*

- **Build:** a plugin `.so` exporting a versioned `struct PluginApi { uint32_t struct_size;
  const char* name; int (*run)(void*); }`; a host that `dlopen`s it, validates
  `struct_size`, and runs it; plus a `dlerror()` path for a missing symbol.
- **Break:** simulate an *older* plugin (smaller `struct_size`) and confirm the host refuses
  it gracefully instead of reading past the end.
- **Explain:** why `std::string`, exceptions and RTTI must not cross the boundary, and how
  `-fvisibility=hidden` interacts with `dlsym`.
- **Done when:** one host binary runs two plugin versions, one of which it partially
  rejects.

#### X08 · Concurrency hardening
*[`14_threads.cpp`](refreshers/14_threads.cpp) ·
[`31_advanced_concurrency.cpp`](refreshers/31_advanced_concurrency.cpp) · 90 min*

- **Build:** a bounded MPMC queue with `std::jthread` workers and `std::stop_token`;
  graceful drain on stop; then run the whole thing under TSan.
- **Break:** read the size without the mutex (seed a race), let TSan point at the exact
  lines, then fix and re-run; then break the condition-variable protocol (missing `notify`
  → lost wake-up, missing predicate loop → spurious wake-up).
- **Explain:** the CV protocol (`unique_lock` + predicate loop + notify), why
  `stop_token` beats a `bool` flag, and what `-fsanitize=thread` cannot see.
- **Done when:** TSan is clean and no tasks are lost across 10 runs.

#### X09 · Async composition
*[`15_async.cpp`](refreshers/15_async.cpp) · 75 min*

- **Build:** the same task via `std::async`, via `packaged_task` + `std::thread`, and via
  `promise`/`future`; a tiny `when_all` over `std::vector<std::future<int>>` that rethrows
  the first exception; a `shared_future` broadcast to two readers.
- **Break:** call `get()` twice on a `std::future` (`future_error`); throw inside a
  `packaged_task` and read the exception out of the future; drop a `std::async` future and
  observe the destructor blocking.
- **Explain:** single-consumer futures vs `shared_future`, `launch::async` vs
  `launch::deferred`, and why `std::async` is a poor thread-pool substitute.
- **Done when:** `when_all` returns every result and propagates exactly one exception.

#### X10 · Platform abstraction for I/O
*[`19_posix_apis.cpp`](refreshers/19_posix_apis.cpp) ·
[`20_windows_apis.cpp`](refreshers/20_windows_apis.cpp) · 75 min*

- **Build:** an `IFile` interface with `open/read/write/close`; a POSIX implementation over
  `UniqueFd` (reuse X01); a `#ifdef _WIN32` implementation mapping a `HANDLE`; a factory
  that returns the right one.
- **Break:** first write the `#ifdef`s inline in the business logic, then collapse them into
  the factory and count how many places you removed.
- **Explain:** fd vs `HANDLE` differences (`int` vs pointer, `read`/`WriteFile`, error
  reporting), path separators, text vs binary mode.
- **Done when:** the business-logic file contains zero `#ifdef _WIN32`.

### P — Peripheral blocks (90+ minutes)

#### P01 · Coroutine generator
*[`10_modern_cpp.cpp`](refreshers/10_modern_cpp.cpp) · 90 min*

- **Build:** a `Generator<T>` with a nested `promise_type` (`initial_suspend`,
  `final_suspend`, `yield_value`, `return_object`, `unhandled_exception`), consumed with a
  range-for over five values.
- **Break:** make `final_suspend` return `suspend_always` without destroying the handle
  (leak — ASan); explain the frame lifetime rule you just violated.
- **Explain:** what `co_await` compiles to, why allocation can be elided, and what
  `std::generator` (C++23) gives you for free.
- **Done when:** a leak-free generator yields the expected sequence under ASan.

#### P02 · Allocator comparison
*[`33_allocators_memory.cpp`](refreshers/33_allocators_memory.cpp) ·
[`29_low_level.cpp`](refreshers/29_low_level.cpp) · 90 min*

- **Build:** `std::list<int>` (or a `vector` of small nodes) with the default allocator, a
  fixed-size pool, a bump/arena allocator, and `std::pmr::monotonic_buffer_resource`;
  100k inserts each, timed and memory-footprinted.
- **Break:** free a single object from the arena and explain why the design forbids it; also
  show `pmr::vector` inside a `monotonic_buffer_resource` never deallocating.
- **Explain:** when a custom allocator earns its complexity, and how provenance/alignment
  rules constrain what you may implement.
- **Done when:** a four-row measurement plus a written recommendation.

#### P03 · Package manager trial
*[`30_build_systems_cmake.cpp`](refreshers/30_build_systems_cmake.cpp) · 90 min*

- **Build:** add `fmt` (or `spdlog`) to the D03 project through vcpkg **or** Conan; document
  the offline fallback (`FetchContent` or a vendored subtree).
- **Break:** pin an exact version and show the reproducibility benefit by reconfiguring in a
  clean build directory; then unpin and observe the drift.
- **Explain:** source vs binary packages, toolchain-file integration, and what supply-chain
  risk you accept by using either.
- **Done when:** a from-scratch configure in a second build directory succeeds with no manual
  steps.

#### P04 · Win32 / MFC skim — **P3, optional**
*[`20_windows_apis.cpp`](refreshers/20_windows_apis.cpp) ·
[`MFC/`](refreshers/MFC) · 90 min*

- **Build:** read the Win32 chapter and the `MFC/` tree and write a ten-bullet summary of
  what is genuinely C++ versus what is framework plumbing; add one Win32 call behind
  `#ifdef _WIN32` inside X10's abstraction.
- **Break:** compile the `#ifdef` branch on Linux and confirm the preprocessor excludes it
  (that is the whole point of X10).
- **Explain:** when MFC is still relevant (legacy maintenance), and why it is out of scope
  for a modern interview loop.
- **Done when:** the summary exists and the cross-platform file still builds on Linux.

#### P05 · Property-based tests and a fuzzer
*[`25_testing.cpp`](refreshers/25_testing.cpp) · 90 min*

- **Build:** invariant-based tests for the LRU cache — "after `put(k,v)`, `get(k)` returns
  `v`" and "capacity is never exceeded" — driven by a loop of random operations; then a
  libFuzzer harness (or a seeded random harness with shrinking) over S12's stack or a TLV
  decoder.
- **Break:** plant a bug the fuzzer can find (an off-by-one in the length check) and let it
  produce a crashing input; minimise it by hand and explain why shrinking matters.
- **Explain:** what a corpus buys you across runs, and when property tests beat
  example-based tests.
- **Done when:** one seeded bug is discovered, minimised and fixed, with the input kept.

### Six-week schedule

Runs alongside [the plan](#6-the-30-day-plan); the "Plan days" column points at the §6 day numbers so nothing has to be renumbered.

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

#### 20-hour route (P0/P1 only)

When there is no time for the full catalogue, this subset carries the highest signal in
≈20 hours:

1. **Warm-ups, 2 h:** W01, W02, W04, W05, W06, W07, W11, W12.
2. **Standards, 3 h:** S01, S05, S07, S08, S10, S12.
3. **Deep, 11 h:** D01, D02, D03, D05, D06, D07, D09, D10, D11, D12, D14.
4. **Systems, 5 h:** X01, X02, X04, X06.

The P block is excluded on this route; it is P2/P3 by design.

### Re-verification rules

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

- **D+2 and D+7 re-runs are unaided.** No `refreshers`, no previous solution. If it does not
  compile from memory, that *is* the finding.
- A drill counts as done only when the "Break" step produced a diagnostic you can explain.
  A green build alone means you typed, not learned.
- Keep the diagnostics (sanitizer reports, linker errors, `static_assert` output) in the
  file as comments — they are the highest-value part of the notes.
- Re-run the week-6 set once a quarter; anything rusty goes back into rotation.

## 6. The 30-day plan

Source: *Senior Engineer Interview Preparation* (Topics 3, 4, and 7), §3.

**Target:** Senior software engineering roles across systems, backend, and general
software engineering. **Market:** Remote international companies.

> Adjust the sequence based on your mock-interview results. Each *Deliverable* is
> evidence of readiness — not merely time spent studying.

> **Daily convention:** open every day with a 30-minute theory block from
> [the drills](#5-theory-drills) — one W drill (15 min) or S drill (30 min), written
> from memory first. The drill clusters named at the top of each week map onto the days
> below; day numbering is unchanged.

### Week 1 — Reactivate your technical skills

**Theory drills:** W01–W14, two per day — types, enums, constness, casts, overloads,
linkage, includes/ADL, structured bindings, traits.

#### Day 1 — Baseline assessment + career inventory
- Solve one medium algorithm problem in 40 minutes using your preferred interview language.
- Implement a small function in idiomatic modern C++ or Rust, with tests.
- Record friction points: decomposition, syntax, speed, debugging, or explaining reasoning.
- Select six projects or achievements for interview preparation.

**Deliverable:** Three weakest areas and six candidate interview stories.

#### Day 2 — Modern C++ refresher
- Review value categories, references, move semantics, forwarding, RAII, object lifetimes, smart pointers, exception safety, templates, concepts, type deduction, and STL containers.
- Implement an LRU cache or a small ownership-sensitive data structure.

**Deliverable:** Working code, tests, and a verbal explanation of ownership and complexity.

#### Day 3 — Rust refresher
- Review ownership, borrowing, lifetimes, trait bounds, generics, Send/Sync, Arc, Mutex, RwLock, error handling, async/await, futures, trait objects, and interior mutability.
- Work through three compiler exercises involving borrowing, lifetimes, or concurrency.

**Deliverable:** Explain why three snippets compile or fail, and fix them.

#### Day 4 — Algorithms I: core data structures
- Practice arrays, strings, hash maps, sets, two pointers, and sliding windows.
- Solve two medium problems under time limits; explain complexity before coding.
- Test empty input, duplicates, and boundary conditions.

**Deliverable:** Two tested solutions with clear complexity analysis.

#### Day 5 — Linux, memory, and debugging
- Review virtual memory, stack vs. heap, page faults, caches, file descriptors, processes, threads, syscalls, and memory mapping.
- Practice investigating a hypothetical memory leak or unexpected CPU spike.
- Review sanitizers, debuggers, profilers, and crash dumps.

**Deliverable:** A structured investigation checklist for production performance issues.

#### Day 6 — Career narrative + first mock
- Prepare a 90-second introduction and explain your contracting period and full-time goals.
- Rehearse one Axcient project and one recent contract project.
- Complete a 45-minute coding mock and review the result.

**Deliverable:** Concise introduction and two project explanations.

#### Day 7 — Recovery and review
- Review errors from the first six days and revisit the two weakest technical topics.
- Keep the day light; avoid adding a large new topic.

**Deliverable:** Updated weakness list and next-week priorities.

---

### Week 2 — Systems depth and production engineering

**Theory drills:** S01, S05, S08, S12, D01, D02 — checked math, `string_view` tokenizer,
Rule of Five, exception guarantees, vector-lite, forwarding.

#### Day 8 — Concurrency fundamentals
- Review mutexes, condition variables, atomics, memory ordering, deadlocks, race conditions, and false sharing.
- Implement a thread-safe bounded queue in C++ or Rust.

**Deliverable:** Implementation, tests, and explanation of synchronization guarantees.

#### Day 9 — Async programming and network services
- Compare threads, event loops, async tasks, and worker pools.
- Review cancellation, timeouts, backpressure, and resource limits.
- Design a concurrent job-processing service and define its overload behavior.

**Deliverable:** Concurrency model with explicit failure and overload handling.

#### Day 10 — Networking and secure communication
- Review TCP/UDP, TLS, connection pooling, gRPC, Protobuf, retries, idempotency, and timeouts.
- Connect these topics to Axcient RPC/security work and your C++ monitoring platform.

**Deliverable:** Explain an RPC request end-to-end, including failures and security.

#### Day 11 — Storage, indexing, and performance
- Review caching, indexes, lookup complexity, I/O bottlenecks, memory allocation, profiling, and benchmark methodology.
- Reconstruct the Axcient recovery-time improvement: baseline, change, measurement, and tradeoffs.

**Deliverable:** A 10–15 minute technical deep dive into the reported recovery-time reduction.

#### Day 12 — Reliability and incident response
- Practice investigating failing backups, intermittent service failures, and missing telemetry.
- Cover reproduction, logs, metrics, tracing, root cause, mitigation, and regression tests.

**Deliverable:** Incident postmortem outline tied to your reliability experience.

#### Day 13 — Algorithms II: trees and graphs
- Practice BFS, DFS, binary search, heaps, and interval problems.
- Solve two timed problems and explain tradeoffs aloud.

**Deliverable:** Two tested solutions without relying on memorized templates.

#### Day 14 — Technical mock interview
- Run a 60-minute session: 35 minutes coding, 15 minutes technical follow-ups, and 10 minutes feedback.

**Deliverable:** Three specific changes for the following week.

---

### Week 3 — Backend design and interview execution

**Theory drills:** S09, S10, D07, D08, D09, D10 — inheritance/slicing, operator sets,
concepts, patterns, PIMPL/NVI, refactoring by SRP/DIP.

#### Day 15 — System design I: event-driven job processing
- Design a job-processing platform with queues, retries, dead-letter queues, idempotency, circuit breakers, and observability.
- Draw on your FastAPI/Celery contract work.

**Deliverable:** Architecture diagram and discussion of failure modes.

#### Day 16 — System design II: high-throughput ingestion
- Design a service that validates, processes, and stores data asynchronously.
- Cover Kafka/RabbitMQ, partitioning, ordering, delivery guarantees, and backpressure.

**Deliverable:** Design that handles traffic spikes and partial failures.

#### Day 17 — System design III: distributed monitoring
- Design monitoring agents, ingestion, time-series storage, alerting, authentication, and Linux/Windows deployment.
- Justify component choices, scalability, and security tradeoffs.

**Deliverable:** End-to-end design with failure and security considerations.

#### Day 18 — Algorithms III: harder patterns
- Practice dynamic programming, heaps, graph traversal, and multi-structure problems.
- Substitute a weak topic from Week 1 if these are already strong.

**Deliverable:** Two timed problems and an error analysis.

#### Day 19 — Resume deep dive: Axcient
- Rehearse the backup agent, storage/cache optimization, cross-platform reliability, and production debugging.
- For each, explain baseline, personal contribution, alternatives, validation, tradeoffs, and results.

**Deliverable:** Three project narratives with anticipated follow-up questions.

#### Day 20 — Behavioral and leadership interview
- Prepare stories about technical disagreement, an incident, ambiguous requirements, mentoring, a failed approach, and a difficult tradeoff.

**Deliverable:** Six concise STAR-style stories with clear personal contribution and outcomes.

#### Day 21 — Full mock: coding + system design
- Simulate two interview rounds with a break between them.
- Review clarity, pacing, assumptions, testing, and response to hints.

**Deliverable:** Ranked list of the five most important remaining weaknesses.

---

### Week 4 — Interview readiness and applications

**Theory drills:** D03, D04, D05, D11, D12, D14 — CMake targets, build matrix, ranges,
GoogleTest, C ABI, cache/branch measurement.

#### Day 22 — Fix the biggest technical weakness
- Choose one topic based on mock results rather than preference.
- Retest the original problem after focused review.

**Deliverable:** Evidence that the original weakness has improved.

#### Day 23 — Modern language and tooling updates
- Review relevant C++20/23 and Rust ecosystem developments, Cargo/CMake, testing, sanitizers, profiling, and build tooling.
- Focus on job-relevant changes, not exhaustive release notes.

**Deliverable:** Explain five modern practices and when to use them.

#### Day 24 — General backend interview
- Practice API design, SQL/indexing, transactions, caching, queues, REST vs. gRPC, authentication, and observability.

**Deliverable:** A 45-minute backend design or debugging session.

#### Day 25 — Remote international interview preparation
- Practice concise English technical communication.
- Prepare availability, time zone, notice period, and preferred employment/contract arrangement.
- Prepare questions about team structure, on-call, ownership, and interview stages.
- Shortlist roles and tailor your resume where needed.

**Deliverable:** Recruiter-screen script and target-job shortlist.

#### Day 26 — Mock coding interview
- Complete a realistic 45–60-minute coding session.
- Speak while solving, test edge cases, and finish with complexity analysis.

**Deliverable:** Complete solution within the time limit, with no major untested assumptions.

#### Day 27 — Mock system design + project deep dive
- Design a system, defend the architecture, then answer follow-up questions about an actual project.

**Deliverable:** Move confidently between high-level architecture and implementation detail.

#### Day 28 — Full interview loop
- Simulate coding, systems, system design, and behavioral rounds with realistic breaks.
- If possible, have another engineer act as interviewer.

**Deliverable:** Final scorecard and last-mile improvements.

#### Day 29 — Targeted review + applications
- Review mistakes, refine project stories, and apply to selected roles.
- Start recruiter conversations rather than waiting for perfect readiness.

**Deliverable:** Final review sheet and active applications.

#### Day 30 — Readiness check + sustainable routine
- Do a light coding warm-up, review your introduction and project stories, and check your application pipeline.
- Avoid cramming a new advanced topic.

**Deliverable:** Readiness assessment and a sustainable ongoing routine.

### After Day 30 — keep the theory warm

Days 1–30 cover drill weeks 1–4 of [the drills](#5-theory-drills). The systems (X)
and peripheral (P) blocks, plus the week-6 re-derivation pass, belong after the loop: run
them at **5 × 45 minutes per week**, and re-run any drill unaided at D+2 and D+7.

## 7. Readiness scorecard

Source: *Senior Engineer Interview Preparation* (Topics 3, 4, and 7), §7.

Check an item **only when you can demonstrate it without relying on notes**. Use the
checklist to identify where another focused practice session will make the biggest
difference; the total is not an absolute measure of ability.

### Coding
- [ ] Solve a medium problem in 35–45 minutes.
- [ ] Explain complexity and test edge cases.
- [ ] Implement and debug unfamiliar code while speaking.

### Technical depth
- [ ] Explain ownership, lifetimes, RAII, and move semantics.
- [ ] Reason about races, deadlocks, and memory ordering.
- [ ] Diagnose a production latency or reliability issue.

### Theory fixation
- [ ] Name the value category of an expression and choose `std::move`/`std::forward` correctly.
- [ ] Predict whether a clash happens at compile time or link time, and explain why (ODR, linkage).
- [ ] State the exception guarantee of code you just wrote — and prove it with a throwing type.
- [ ] Pick a memory ordering for a flag or counter and justify it.
- [ ] Keep a public header ABI-stable (PIMPL, versioned struct, `extern "C"` boundary).
- [ ] Explain when a ranges pipeline is lazy and when laziness costs performance.
- [ ] Compare default, pool, arena, and PMR allocation for one concrete workload.

> Train these with [the drills](#5-theory-drills): W04–W06 and S08/D02 for the first
> two, S12 for guarantees, X08 for ordering, D09/D12/X07 for ABI, D05 for ranges, P02 for
> allocators.

### System design
- [ ] Lead a 45-minute design discussion.
- [ ] Explain scaling, failure recovery, and backpressure.
- [ ] Discuss data consistency, security, and observability.

### Experience and communication
- [ ] Deliver a clear 90-second introduction.
- [ ] Deep-dive into three resume projects.
- [ ] Answer behavioral questions with concrete outcomes.

### Job search
- [ ] Identify suitable remote international roles.
- [ ] Explain the contracting period and preferred next role.
- [ ] Complete at least one full mock interview loop.

---

### Suggested interpretation

| Status | What to do next |
|--------|-----------------|
| Not yet reliable | Practice the skill with notes, then repeat without notes under a time limit. |
| Mostly reliable | Repeat in a mock setting and work on clarity, speed, and edge cases. |
| Interview-ready | Keep it sharp with brief spaced practice; prioritize remaining weak areas. |

---

> **Final reminder:** Don't build a large portfolio project solely for interview
> preparation. Your existing work is rich material. Spend the time reconstructing
> technical details, practicing coding, and rehearsing explanations. Start selected
> applications before **Day 30** rather than waiting to feel perfectly ready.

## 8. Reference material (not numbered)

Not everything in `examples/` deserves a number in the ladder. The rule is simple:

> An item gets a number when a candidate can build it from an empty file in one sitting, on
> this machine, with no code generation and no platform-specific toolchain.

The files below fail that test — they need `protoc`, a Windows SDK, a POSIX-only service
manager, or a third-party HTTP stack that is not installed here. They are still useful as
*reading*, and several are the seed for a numbered item.

| File | Why it is not an item | Reading value |
|------|-----------------------|---------------|
| `examples/auth_client.cpp` | Needs `curl`, `gnutls` and `jwt-cpp`; three system libraries, none vendored here. | How a real auth client composes TLS + JWT + JSON. |
| `examples/protobuf.cpp`, `examples/*.proto` | Requires `protoc` code generation before it compiles; the artefact would be the generated code, not the exercise. | Wire format, `optional`/`repeated`, versioning. |
| `examples/oauth2_no_pkce.cpp` | Deliberately the *wrong* OAuth flow — useful to read, harmful to memorise as a pattern. | Why PKCE exists; what an attacker does without it. |
| `examples/windows_service.cpp` | Win32 service control manager only. | `SERVICE_TABLE_ENTRY`, stop-handling, `#ifdef _WIN32` structure. |
| `examples/windows_map_smb.cpp` | Win32 memory-mapped SMB share. | `CreateFileMapping`/`MapViewOfFile` lifecycle. |
| `examples/windows_com_map_smb.cpp` | Win32 COM + SMB. | COM ref-counting, `CoInitializeEx`, `IUnknown`. |
| `examples/image_parser.cpp`, `examples/image_processing.cpp` | Fragments with no build target and no test; would need a real image format to be an exercise. | Pixel-buffer ownership, stride, `memcpy` overlap. |
| `examples/singleton.cpp` | One-screen demonstration of Meyers singleton; too small for a number. | Thread-safe static initialisation. |
| `examples/thread_watchdog.cpp` | A fragment; the timer item is `028 --- timer_heap_scheduler` and takes `watchdog.cpp` as its seed. | Supervision loops, `sleep_for` vs condition variables. |
| `examples/Performance/*` (except the seeds below) | Micro-benchmarks in isolation: `memcpy`, `memset`, `simd`, `bit_manipulation`, `cache_opt`, `deadlock_demo`, `lockfree`, `logger`, `monitor_cv`, `polymorphism`, `allocator_minimal`, `spsc_ring_buffer_with_condvar`, `pimpl`, `singleton`. | Each maps to a drill (`D14`, `X08`, `P02`) rather than an artefact. |
| `practices/auto_car/` | A complete CMake **and** Bazel project, kept as a worked example. `bazel` is not installed here, and it is a codebase to read, not an exercise to write. | Layered CMake targets, `BUILD.bazel` equivalence, test layout. |
| `algorithms/` | Nine topic folders, mostly Python and Java. The four C++ topics became `012`–`015`. | Side-by-side algorithm notes in other languages. |
| `refreshers/*.cpp` | Chapter-length treatments used by §5; numbering them would duplicate the drill track. | The theory source every drill points at. |


### Seeds that became items

Not hand-maintained: this is the `source` column of `catalog/ladder.toml` for every
row that has one, so the table and the manifest cannot drift apart.

| Seed | Item |
|------|------|
| `refreshers/09_move_and_copyelision.cpp` | 001 |
| `examples/Performance/file_raii.cpp`, `examples/ffi_raii_inference_handle.cpp` | 002 |
| `refreshers/24_exceptions.cpp` | 004 |
| `examples/Performance/shared_ptr.cpp`, `examples/ptr_wrapper.cpp` | 005 |
| `refreshers/12_modern_utilities.cpp` | 006 |
| `examples/generic_container.cpp` | 007 |
| `refreshers/08_containers.cpp` | 008 |
| `refreshers/08_containers.cpp` | 009 |
| `examples/circ_buffer.cpp`, `examples/Performance/circ_buf_thread_safe.cpp` | 010 |
| `examples/file_int_iter.cpp` | 016 |
| `refreshers/23_advanced_templates.cpp` | 019 |
| `examples/template_sfinae.cpp` | 020 |
| `examples/factory.cpp`, `examples/observer.cpp` | 021 |
| `refreshers/31_advanced_concurrency.cpp` | 023 |
| `examples/Performance/queue_thread_safe.cpp`, `examples/thread_queue.cpp` | 024 |
| `examples/thread_pool.cpp` | 025 |
| `examples/request_queue.cpp` | 026 |
| `examples/observer.cpp`, `examples/event_dispatcher.cpp` | 027 |
| `examples/watchdog.cpp`, `examples/Performance/monitor_cv_adv.cpp` | 028 |
| `examples/Performance/spsc_ring_buffer.cpp`, `examples/Performance/lockfree_cas.cpp` | 029 |
| `examples/bin_parser.cpp`, `examples/packet_receiver.cpp` | 030 |
| `refreshers/22_network_ipc.cpp` | 031 |
| `refreshers/26_design_patterns.cpp` | 035 |
| `examples/Performance/allocator_arena.cpp`, `examples/Performance/allocator_pool.cpp` | 036 |
| `refreshers/16_classes.cpp` | 040 |
| `refreshers/18_solid.cpp` | 042 |
| `refreshers/15_async.cpp` | 043 |

The **16** items with no seed at all — 003, 011, 012, 013, 014, 015, 017, 018, 022, 032, 033, 034, 037, 038, 039, 041 — were
written for this ladder, and the README of each says so under Provenance.
Everything above is reading material; the ladder itself is `000 --- INDEX.md`.

### Exercise → existing C++ code

Each catalogue row names the closest existing material. The map, by area:

| Area | Where it lives |
|------|----------------|
| Ownership, smart pointers, RAII | [`refreshers/13_smart_pointers.cpp`](refreshers/13_smart_pointers.cpp), [`examples/ptr_wrapper.cpp`](examples/ptr_wrapper.cpp) |
| Move semantics, value categories | [`refreshers/09_move_and_copyelision.cpp`](refreshers/09_move_and_copyelision.cpp), [`refreshers/07_value_categories.cpp`](refreshers/07_value_categories.cpp) |
| Threads, concurrency, atomics | [`refreshers/14_threads.cpp`](refreshers/14_threads.cpp), [`refreshers/31_advanced_concurrency.cpp`](refreshers/31_advanced_concurrency.cpp) |
| Thread pool / queues | [`examples/thread_pool.cpp`](examples/thread_pool.cpp), [`examples/thread_queue.cpp`](examples/thread_queue.cpp) |
| Allocators & memory | [`refreshers/33_allocators_memory.cpp`](refreshers/33_allocators_memory.cpp) |
| Templates, type traits, SFINAE | [`refreshers/23_advanced_templates.cpp`](refreshers/23_advanced_templates.cpp), [`examples/template_sfinae.cpp`](examples/template_sfinae.cpp) |
| Parsing, protocols, IPC | [`examples/bin_parser.cpp`](examples/bin_parser.cpp), [`examples/packet_receiver.cpp`](examples/packet_receiver.cpp) |
| Patterns (observer, factory, plugin) | [`examples/observer.cpp`](examples/observer.cpp), [`refreshers/26_design_patterns.cpp`](refreshers/26_design_patterns.cpp) |
| SOLID / refactoring | [`refreshers/18_solid.cpp`](refreshers/18_solid.cpp) |
| Algorithms practice | [`algorithms/`](algorithms/README.md) |

## 9. Conventions

- **The number is the position in the curriculum, not a chapter id.** It never changes; the
  ladder is complete, and a future item takes the next free number.
- **Directory names contain spaces** — `001 --- move_semantics_rule_of_five` — so they read as
  ladder rows in any listing. `cmake`, `ctest` and `g++` handle them, and markdown links use
  `<...>` targets.
- **Comments carry the *why*:** the `/// @file` header states the problem and the traps, the
  implementation sits in `namespace ladder`, and every non-obvious decision carries a
  `// why:` line. No `TODO`, no `FIXME`, no hidden global state.
- **Determinism.** No clocks, no unseeded randomness, no network, no real files: an LCG with a
  fixed seed rather than `std::random_device`, `std::istringstream` rather than `ifstream`.
  A failure must reproduce exactly.
- **Claims that can be measured must be measured.** An item that says "`reserve` avoids
  reallocation" ships a test that counts copies, and its README quotes what the test asserts.
- **Drill ids are stable.** `W01`…`P05` are referenced from item READMEs, from the catalogue
  and from the INDEX; changing one means updating all three, which `verify.py` checks.

## 10. Appendix — API sketches

The original 30 challenge sketches are folded into the tables above (their priorities and
senior signals); they are preserved here as concrete API shapes.

### Core system sketches

```cpp
// 1. In-Memory Key-Value Store
class KvStore {
public:
    void set(std::string key, std::string value);
    std::optional<std::string> get(std::string_view key) const;
    bool erase(std::string_view key);
};
// std::string vs std::string_view; const correctness; complexity. Extension: TTL.

// 2. Thread-Safe Counter
class Counter { public: void increment(); size_t value() const; };
// std::mutex vs std::atomic<size_t>; false sharing; memory ordering.

// 3. LRU Cache  — get(key)/put(key,value), fixed capacity.
// unordered_map + list; iterator stability; O(1); move semantics.

// 4. Token Bucket Rate Limiter  — allow() respects the rate limit.
// std::chrono; time precision; thread safety.

// 5. Thread Pool
class ThreadPool {
public:
    explicit ThreadPool(size_t n);
    ~ThreadPool();
    template<class F> void enqueue(F&& task);
};
// condition variables; graceful shutdown; exception propagation; work stealing.
```

### Value semantics & RAII

```cpp
// 6. Small Smart Pointer — minimal unique_ptr-like type.
// Rule of 5; move ctor/assignment; deleted copy; ownership modeling.

// 7. RAII File Wrapper — wrap FILE* or a file descriptor.
// Resource acquisition in ctor; destructor correctness; exception safety.

// 8. Scope Guard — execute a function on destruction.
// Lambda capture; move-only callable; noexcept destructor.
```

### Algorithmic but senior-scoped

```cpp
// 9. Streaming Median — maintain the median as numbers arrive.
// Two heaps; complexity tradeoffs; priority_queue.

// 10. Top-K Frequent Elements — heap vs partial_sort; complexity.

// 11. Generic Binary Search
template<typename It, typename T>
It binary_search(It begin, It end, const T& value);
// Iterator categories; random access vs forward constraints.

// 12. Flatten Nested Vector — vector<vector<int>> -> vector<int>.
// reserve optimisation; move semantics; cache locality.
```

### Design & abstraction

```cpp
// 13. Plugin System with Interfaces
struct Plugin {
    virtual ~Plugin() = default;
    virtual std::string name() const = 0;
    virtual void execute() = 0;
};
// Virtual destructors; ownership of instances; factory pattern.

// 14. Expression Evaluator — parse "3 + 4 * 2".
// Separate parsing/evaluation; error strategy; std::variant tokens.

// 15. State Machine (Circuit Breaker) — Closed / Open / HalfOpen.
// Enum vs class hierarchy; time-based transitions; thread safety.
```

### Error handling & safety

```cpp
// 16. Safe Division API
std::expected<double, Error> divide(double a, double b);
// std::expected (C++23) or std::optional; exception vs value-based errors.

// 17. Config Loader — parse a simple config file into a struct.
// Exception boundaries; validation vs parsing separation.

// 18. Retry Utility
template<typename F>
auto retry(F&& f, int attempts);
// Perfect forwarding; noexcept correctness; backoff.
```

### Concurrency & synchronisation

```cpp
// 19. Bounded Blocking Queue — push() / pop().
// condition_variable; spurious wakeups; shutdown signaling.

// 20. Producer-Consumer System — one producer, multiple consumers.
// Data-race avoidance; graceful shutdown; performance tradeoffs.

// 21. Lock-Free Stack (Simplified) — std::atomic<Node*>.
// ABA problem; memory ordering; why production code is hard.
```

### Modern C++ mastery

```cpp
// 22. Custom Iterator — iterator for a custom container.
// Iterator traits; STL compatibility.

// 23. Small Vector — like llvm::SmallVector.
// Inline storage; alignment; move semantics.

// 24. Type-Erased Callable (mini std::function).
// Type erasure; virtual dispatch; heap-allocation tradeoffs.
```

### Systems thinking in miniature

```cpp
// 25. Metrics Collector — counters, gauges.
// Thread safety; API ergonomics; lock granularity.

// 26. Event Bus — subscribe/publish.
// Observer pattern; lifetime management; weak_ptr.

// 27. Memory Pool Allocator — allocate fixed-size blocks.
// Fragmentation; custom allocator interface.

// 28. Deduplicator with Bounded Memory — stream strings, deduplicate.
// Bloom filter; false positives.

// 29. Domain Model with Invariants — e.g. BankAccount.
// Private constructors; factory methods; invariant enforcement.

// 30. Refactor a Bad API
std::vector<std::string> process(std::vector<std::string> data);
// Clear ownership; better naming; composable functions; error modeling;
// value vs reference correctness; exception safety.
```
