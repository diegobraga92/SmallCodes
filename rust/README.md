# Rust Interviewing

Self-contained interview-prep hub for **senior Rust / backend** roles. Everything for the
Rust track lives in this folder, alongside the exercise crates.

**Sources:** *C++ and Rust Coding Interview Exercises* (§1 core, §3 Rust drills, §4 order)
and the original `ideas.txt` (40 senior-scoped Rust challenges).

## Files

| File | Contents |
|------|----------|
| [`000 --- INDEX.md`](<practices/000 --- INDEX.md>) | **Start here.** The numbered ladder: 62 items, ordered by increasing difficulty, with priority, timebox, state and provenance. |
| [`exercises.md`](exercises.md) | The catalogue behind the ladder: scope and senior signal per item, first pass, follow-ups per role. |
| [`theory_drills.md`](theory_drills.md) | 55 time-boxed theory drills (15–90 min) mapped one-to-one onto every `refreshers` chapter, with coverage matrix, six-week schedule and reverse index. |
| [`practice_plan.md`](practice_plan.md) | The day-by-day 30-day preparation plan (Weeks 1–4). |
| [`readiness_scorecard.md`](readiness_scorecard.md) | Readiness checklist and status interpretation. |
| [`verify.sh`](practices/verify.sh) | Builds and tests every numbered crate in ladder order. |

## The numbered ladder

Every exercise is a directory named `NNN --- slug`, numbered by **increasing difficulty**
and seniority — `001` is FizzBuzz, `062` is a TCP mailbox server. Numbers are permanent:
they never shift and are never reused, so a `planned` slot stays reserved without leaving a
broken directory behind.

| Tier | Numbers | Theme |
|------|---------|-------|
| T0 | 001–008 | Warm-ups: strings, loops, integer edge cases |
| T1 | 009–018 | Core language: ownership, errors, iterators, lifetimes, config |
| T2 | 019–028 | Data structures: LRU, ring buffer, TTL store, heaps, trees, graphs |
| T3 | 029–038 | Concurrency: atomics, `Condvar` queues, pools, timers, metrics |
| T4 | 039–047 | Protocols and resilience: TLV, framing, retries, rate limits, breakers |
| T5 | 048–049 | `unsafe` and FFI boundaries |
| T6 | 050–053 | Async and runtimes: worker pools, `JoinSet`, shutdown, mini executor |
| T7 | 054–061 | Backend: routers, CRUD, JWT, SQLx, DI, typestate, plugins, DDD |
| T8 | 062 | Servers: TCP mailbox |

**All 62 are implemented** — crate, tests, demo binary and README per item, and
`practices/verify.sh` builds and tests every one of them. The manifest
([`../catalog/ladder.toml`](../catalog/ladder.toml)) stays the source of truth: the INDEX is
generated from it, and `python3 catalog/verify.py` proves the numbers, directories, links and
indexes agree. New slots get the next free number; existing numbers never move.

```sh
python3 catalog/gen_index.py     # regenerate 000 --- INDEX.md
python3 catalog/verify.py        # numbering + links + artefact contract
./verify.sh                           # cargo test every numbered crate
```

Multi-crate items keep their parts as subdirectories: `054 --- simple_router/` holds `axum/`
and `actix/` side by side. A `reference/` subdirectory means something different — context
the item is built *around* but never compiles: `049 --- safe_wrapper_over_ffi/reference/`
is the C/C++ side of the FFI boundary, `056 --- jwt_auth/reference/` is the SQLite/Axum
sketch the crate supersedes, and `030`, `054` and `057` keep their original one-file
prototypes there.

## How to use

- Start with [`000 --- INDEX.md`](<practices/000 --- INDEX.md>) and work **in number order**; the
  ordering is the curriculum. [`exercises.md`](exercises.md) §D gives a six-item first pass
  if you need a shorter route.
- When an exercise exposes a theory gap, run the matching drill in
  [`theory_drills.md`](theory_drills.md) before moving on — 15–90 minutes, ending in a
  deliberate failure you have to explain. Each INDEX row lists its drills.
- Follow [`practice_plan.md`](practice_plan.md) as a sequence, but adjust based on
  mock-interview results.
- Treat each deliverable as **evidence of readiness** — not merely time spent studying.
- For project stories, distinguish your personal contribution from team outcomes and
  **never invent metrics or implementation details**.

## Theory coverage

The exercise catalogue is interview-shaped, so it does not by itself guarantee that every
refresher chapter has been *retrieved* from memory. [`theory_drills.md`](theory_drills.md)
closes that gap:

- **55 drills** over five blocks — W (14 × 15 min), S (12 × 30 min), D (14 × 45–60 min),
  X (10 × 60–90 min), P (5 × 90+ min) — ≈40 focused hours in total.
- **One row per Refreshers entry**: 22 numbered chapters, `_rust_review.rs`, four
  `examples/` files, `modules/` and `play/` = 29 rows in the coverage matrix.
- Every drill runs the same five-step ladder: recall, build, **break**, explain,
  productionise. The break step is where the learning is; a green build alone proves
  nothing.
- A **20-hour P0/P1 route** exists for weeks when the full catalogue does not fit, and the
  six-week schedule is keyed to `practice_plan.md` day numbers without renumbering.
- Chapters 16 and 21 are extended beyond their text (a *fallible* typestate transition;
  `JoinSet` and cancellation tokens), and chapter 14's quickcheck/criterion coverage is
  drilled until shrinking and `black_box` discipline become habits rather than mentions.

Larger reference projects live in [`projects/`](projects) (`jwt-auth`,
`axum-webserver`, `taskflow`, `kafka-event-processor`, `rust-payment-engine`) and refreshers
in [`refreshers/`](refreshers). They are *not* numbered — the ladder is for
interview-sized artefacts you build from scratch.

## Priority legend

| Priority | Meaning |
|----------|---------|
| **P0** | Practice first — highest signal for senior loops. |
| **P1** | Important next. |
| **P2** | Specialized / advanced. |
| **P3** | Defer unless the target role demands it. |
