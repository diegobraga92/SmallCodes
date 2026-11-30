# C++ Interviewing

Self-contained interview-prep hub for **senior C++ / systems / backend** roles.
Everything needed for the C++ track lives in this folder.

**Sources:** two prep PDFs — *C++ and Rust Coding Interview Exercises* (prioritised
practice guide) and *Senior Engineer Interview Preparation* (Topics 3, 4, 7).

## Files

| File | Contents |
|------|----------|
| [`exercises.md`](exercises.md) | Merged, prioritised C++ exercise catalogue (core systems, language drills, algorithms) with API sketches. |
| [`theory_drills.md`](theory_drills.md) | Time-boxed theory-fixation drills — at least one per `Refreshers/` chapter, in 15–90 minute blocks. |
| [`practice_plan.md`](practice_plan.md) | The day-by-day 30-day preparation plan (Weeks 1–4). |
| [`readiness_scorecard.md`](readiness_scorecard.md) | Readiness checklist and status interpretation. |

## How to use

- Start with [`exercises.md`](exercises.md) §D ("Suggested first pass"), then work §A/B/C by priority.
- Use [`theory_drills.md`](theory_drills.md) for theory: a 15-minute warm-up before a coding
  session, a longer drill when a chapter feels shaky.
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
| Ownership, smart pointers, RAII | [`Refreshers/13_smart_pointers.cpp`](../Refreshers/13_smart_pointers.cpp), [`Examples/ptr_wrapper.cpp`](../Examples/ptr_wrapper.cpp) |
| Move semantics, value categories | [`Refreshers/09_move_and_copyelision.cpp`](../Refreshers/09_move_and_copyelision.cpp), [`Refreshers/07_value_categories.cpp`](../Refreshers/07_value_categories.cpp) |
| Threads, concurrency, atomics | [`Refreshers/14_threads.cpp`](../Refreshers/14_threads.cpp), [`Refreshers/31_advanced_concurrency.cpp`](../Refreshers/31_advanced_concurrency.cpp) |
| Thread pool / queues | [`Examples/thread_pool.cpp`](../Examples/thread_pool.cpp), [`Examples/thread_queue.cpp`](../Examples/thread_queue.cpp) |
| Allocators & memory | [`Refreshers/33_allocators_memory.cpp`](../Refreshers/33_allocators_memory.cpp) |
| Templates, type traits, SFINAE | [`Refreshers/23_advanced_templates.cpp`](../Refreshers/23_advanced_templates.cpp), [`Examples/template_sfinae.cpp`](../Examples/template_sfinae.cpp) |
| Parsing, protocols, IPC | [`Examples/bin_parser.cpp`](../Examples/bin_parser.cpp), [`Examples/packet_receiver.cpp`](../Examples/packet_receiver.cpp) |
| Patterns (observer, factory, plugin) | [`Examples/observer.cpp`](../Examples/observer.cpp), [`Refreshers/26_design_patterns.cpp`](../Refreshers/26_design_patterns.cpp) |
| SOLID / refactoring | [`Refreshers/18_solid.cpp`](../Refreshers/18_solid.cpp) |
| Algorithms practice | [`../Algorithms/`](../Algorithms/README.md) |

## Theory coverage

Every chapter in [`Refreshers/`](../Refreshers) is exercised by something in this folder:

- **One drill per chapter** — [`theory_drills.md`](theory_drills.md) maps all 35 numbered
  chapters (plus `MFC/` and `_cpp_review.cpp`) to drill IDs in its coverage matrix, and its
  reverse index goes from `Refreshers/NN_*.cpp` back to the drills.
- **Interview-shaped practice** for the chapters carrying the most senior signal stays in
  tables A–C of [`exercises.md`](exercises.md).
- **Budget:** the full theory track is ≈40 focused hours; the P0/P1 subset is ≈20 hours.
