# C++ Interviewing

Self-contained interview-prep hub for **senior C++ / systems / backend** roles.
Everything needed for the C++ track lives in this folder.

**Sources:** two prep PDFs — *C++ and Rust Coding Interview Exercises* (prioritised
practice guide) and *Senior Engineer Interview Preparation* (Topics 3, 4, 7).

## Files

| File | Contents |
|------|----------|
| [`000 --- INDEX.md`](<practices/000 --- INDEX.md>) | **Start here.** The numbered ladder: 41 items, ordered by increasing difficulty, with priority, timebox, state and seed. |
| [`exercises.md`](exercises.md) | The catalogue behind the ladder: scope and senior signal per item, first pass, follow-ups per role, API sketches. |
| [`theory_drills.md`](theory_drills.md) | Time-boxed theory-fixation drills — at least one per `refreshers/` chapter, in 15–90 minute blocks. |
| [`practice_plan.md`](practice_plan.md) | The day-by-day 30-day preparation plan (Weeks 1–4). |
| [`readiness_scorecard.md`](readiness_scorecard.md) | Readiness checklist and status interpretation. |
| [`REFS.md`](REFS.md) | Reference-only material that is deliberately *not* numbered, and why. |
| [`CMakeLists.txt`](practices/CMakeLists.txt) | Umbrella project: builds and tests every implemented item, discovered automatically. |

## The numbered ladder

Every exercise becomes a directory named `NNN --- slug`, numbered by **increasing
difficulty** — `001` is the Rule of Five, `043` is a C++20 coroutine mini-task. Numbers are
permanent: they never shift and are never reused, so a reserved-but-empty number costs
nothing and leaves no broken directory behind.

| Tier | Numbers | Theme |
|------|---------|-------|
| T0 | 001–006 | Value semantics, RAII, error modelling |
| T1 | 007–018 | Containers and algorithmics |
| T2 | 019–022 | Templates, type erasure, parsing |
| T3 | 023–029 | Concurrency and synchronisation |
| T4 | 030–035 | Protocols, parsing, resilience |
| T5 | 036–039 | Memory, allocation, diagnosis |
| T6 | 040–043 | Design and senior judgement |

**32 of 43** are implemented today: the ladder is reserved in
[`../../catalog/ladder.toml`](../catalog/ladder.toml), every other row still reads
`planned`. The manifest is the source of truth, the INDEX is generated from it, and
`python3 catalog/verify.py` proves numbers, directories, links and indexes agree.

```sh
cmake -S cpp/practices -B cpp/practices/build     # configure
cmake --build cpp/practices/build -j                 # build
ctest --test-dir cpp/practices/build --output-on-failure
```

An item `NNN --- slug/` must contain `main.cpp` and a `CMakeLists.txt` that registers at
least one `add_test`; the umbrella picks it up in number order with no edit. Item `037`
(sanitizers) is built with `-DLADDER_SANITIZE=ON`.

## How to use

- Start with [`000 --- INDEX.md`](<practices/000 --- INDEX.md>) and work **in number order**; the
  ordering is the curriculum. [`exercises.md`](exercises.md) §D gives the six-item first
  pass if you want the shortest high-signal route.
- Use [`theory_drills.md`](theory_drills.md) for theory: a 15-minute warm-up before a coding
  session, a longer drill when a chapter feels shaky. Each INDEX row lists its drills.
- Read [`REFS.md`](REFS.md) before assuming an existing file is an exercise — several are
  reference-only because they need `protoc`, a Windows SDK or an uninstalled HTTP stack.
- Follow [`practice_plan.md`](practice_plan.md) as a sequence, but adjust based on mock-interview results.
- Treat each deliverable as **evidence of readiness** — not merely time spent studying.
- For project stories, distinguish your personal contribution from team outcomes and
  **never invent metrics or implementation details**.

## Priority legend

| Priority | Meaning |
|----------|---------|
| **P0** | Practice first — highest signal for senior loops. |
| **P1** | Important next. |
| **P2** | Specialized / advanced. |
| **P3** | Defer unless the target role demands it. |

## Exercise → existing C++ code

[`exercises.md`](exercises.md) links each exercise to the closest existing material:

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

`practices/auto_car/` stays an unnumbered project: it is the only place with a real
CMake **and** Bazel setup, and it is meant to be read, not re-written. [`REFS.md`](REFS.md)
lists the rest of the file-by-file decisions.

## Theory coverage

Every chapter in [`refreshers/`](refreshers) is exercised by something in this folder:

- **One drill per chapter** — [`theory_drills.md`](theory_drills.md) maps all 35 numbered
  chapters (plus `MFC/` and `_cpp_review.cpp`) to drill IDs in its coverage matrix, and its
  reverse index goes from `refreshers/NN_*.cpp` back to the drills.
- **Interview-shaped practice** for the chapters carrying the most senior signal stays in
  tables A–C of [`exercises.md`](exercises.md), with the ladder number in the first column of
  every row.
- **Budget:** the full theory track is ≈40 focused hours; the P0/P1 subset is ≈20 hours.

