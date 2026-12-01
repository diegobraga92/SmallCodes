# Rust track — ladder, catalogue, drills and plan

The Rust interview-prep track for **senior Rust / backend** roles: 62 numbered exercise
crates in one ladder, the catalogue that explains them, 55 time-boxed theory drills, the
30-day plan and the readiness checklist. The crates live next door in `practices/`; this
file is the whole written track, so no sentence here points at a second document that can
drift out of date.

**Sources:** *C++ and Rust Coding Interview Exercises* (§1 core, §3 Rust drills, §4 order)
and the original `ideas.txt` (40 senior-scoped Rust challenges).

**Status: 62 of 62 implemented** — crate, tests, demo binary and README per item.
[`practices/000 --- INDEX.md`](<practices/000 --- INDEX.md>) is the generated ledger (state,
box, provenance per row); this file carries the reasoning, the scope and the drill mapping.

## Contents

| § | What is here |
|---|--------------|
| [1](#1-read-this-first) | Read this first — the working method |
| [2](#2-checking-the-work) | Checking the work — the gates |
| [3](#3-the-ladder) | The ladder — tiers, numbering, multi-crate items |
| [4](#4-the-catalogue) | The catalogue — all 62 items in three tables |
| [5](#5-theory-drills) | Theory drills — 55 drills, coverage matrix, schedule |
| [6](#6-the-30-day-plan) | The 30-day plan |
| [7](#7-readiness-scorecard) | Readiness scorecard |
| [8](#8-reference-material-not-numbered) | Reference material — not numbered, and why |
| [9](#9-conventions) | Conventions |

## 1. Read this first

- Start with [`000 --- INDEX.md`](<practices/000 --- INDEX.md>) and work **in number
  order** — the ordering is the curriculum. §4 gives a six-item first pass when you need a
  shorter route.
- When an exercise exposes a theory gap, run the matching drill in §5 **before** moving on:
  15–90 minutes, ending in a deliberate failure you have to explain. Each INDEX row lists
  its drills, and the Drills column in §4 links straight to them.
- Follow §6 as a sequence, but adjust it on mock-interview results rather than on taste.
- Treat each deliverable as **evidence of readiness** — not merely time spent studying.
- For project stories, distinguish your personal contribution from team outcomes and
  **never invent metrics or implementation details**.

### How to practise one exercise

For each 30–60 minute session:

1. Spend 5 minutes designing the API on paper first.
2. Write clean, idiomatic Rust; let the borrow checker guide the design.
3. Add 2–3 unit tests.
4. Explain the tradeoffs aloud: ownership/borrowing, trait vs enum, sync vs async, error
   modeling, complexity.
5. Explain how you would productionise it.

That mimics senior interviews far better than pure algorithm grinding.

**Theory first.** Open each session with 5 minutes of unaided recall: state the rule
(ownership, elision, error taxonomy, cancellation) before touching the keyboard. §5
provides 55 time-boxed drills that target exactly those gaps, one per `refreshers` chapter.

**Work in number order.** [`000 --- INDEX.md`](<practices/000 --- INDEX.md>) is the ordered
ladder — `001` FizzBuzz through `062` TCP mailbox — and the only place where numbers, state
and provenance live. §4 keeps the same numbers but groups items by theme, so a theme can be
practised in isolation without losing its place in the ladder.

## 2. Checking the work

[`../catalog/ladder.toml`](../catalog/ladder.toml) is the single source of truth: the INDEX
is generated from it, and `verify.py` proves that numbers, directories, links and indexes
agree. New slots get the next free number; existing numbers never move.

```sh
python3 catalog/gen_index.py          # regenerate practices/000 --- INDEX.md
python3 catalog/verify.py --strict    # numbering + links + artefact contract + study debt
./verify.sh                           # cargo test every numbered crate (inside practices/)
```

An item is one crate named after its slug (`name = "<slug>"` in `Cargo.toml`) with at least
one `#[test]`, and it must satisfy the contract in
[`../docs/ARTEFACT.md`](../docs/ARTEFACT.md): the four README sections (`Problem`,
`Why this design`, `Complexity`, `What breaks`) plus a `// SAFETY:` note on every `unsafe`
block. `verify.py --strict` is the release gate; `--audit` prints comment/why density per
item when you want to know where the prose is thin.

Multi-crate items keep their parts as subdirectories: `054 --- simple_router/` holds `axum/`
and `actix/` side by side, one number, one row. A `reference/` subdirectory means something
different — context the item is built *around* but never compiles:
`049 --- safe_wrapper_over_ffi/reference/` is the C/C++ side of the FFI boundary,
`056 --- jwt_auth/reference/` is the SQLite/Axum sketch the crate supersedes, and `030`,
`054` and `057` keep their original one-file prototypes there.

## 3. The ladder

Every exercise is a directory named `NNN --- slug`, numbered by **increasing difficulty**
and seniority — `001` is FizzBuzz, `062` is a TCP mailbox server. Numbers are permanent:
they never shift and are never reused, so a reserved slot costs nothing and leaves no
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

**All 62 are implemented**: crate, tests, demo binary and README per item, and
`practices/verify.sh` builds and tests every one of them. Inside a tier the order runs
deterministic → stateful → concurrent → I/O → design, which is also the order to practise
them in.

## 4. The catalogue

The tables below keep the ladder numbers but group the items **by theme and priority**, so
a theme can be practised in isolation without losing its place in the ladder. Each row gives
the scope and the senior signal, the interview box, and the drills that fixate the theory
behind it — that column links into §5, and the `#` cell links to the item itself.

| Priority | Meaning |
|----------|---------|
| **P0** | Practice first — highest signal for senior loops. |
| **P1** | Important next. |
| **P2** | Specialised / advanced. |
| **P3** | Defer unless the target role demands it. |

Times are approximate interview-sized sessions (45–60 min box, including basic testing).
Advanced topics (mini async executor, lock-free queues) deserve separate learning sessions
rather than a forced interview-length limit. State, box and provenance per row live in the
generated INDEX, not here.

### A. Core system exercises

| # | P | Exercise | Scope / senior signal | Time | Drills |
|---|----|----------|----------------------|------|--------|
| [030](<practices/030 --- bounded_blocking_queue>) | P0 | Bounded blocking queue | Blocking push/pop, close, blocked waiters; `Mutex` + `Condvar`, deadlock awareness, backpressure. | 45–60 min | [S04](#s04--bounded-blocking-queue-with-condvar), [X04](#x04--deadlock-and-poisoning-lab) |
| [031](<practices/031 --- thread_pool>) | P0 | Thread pool | `execute` an `FnOnce() + Send + 'static`; worker lifecycle, `mpsc`, graceful shutdown/`Drop`. | 45–60 min | [D02](#d02--thread-pool-with-graceful-shutdown), [X03](#x03--contention-migration-with-measurements) |
| [019](<practices/019 --- lru_cache>) | P0 | LRU cache | O(1) average get/put and capacity eviction; `HashMap` + ordering, complexity. | 30–45 min | [D01](#d01--unsafe-free-o1-lru) |
| [039](<practices/039 --- tlv_binary_protocol>) | P0 | TLV binary protocol | Encode/decode type-length-value messages; bounds, endianness, malformed input. | 40–60 min | [W01](#w01--scalars-shadowing-overflow) |
| [040](<practices/040 --- backup_manifest_diff>) | P0 | Backup manifest diff | Compare two manifests and report added/deleted/modified; start without filesystem scanning. | 40–60 min | [S11](#s11--the-four-test-kinds) |
| [043](<practices/043 --- token_bucket_rate_limiter>) | P1 | Token bucket rate limiter | `try_acquire`, time-based refill, injectable clock, then synchronisation; `Instant` vs `SystemTime`, deterministic testing. | 30–45 min | [S08](#s08--arcmutex-vs-arcatomic-vs-rwlock-measured) |
| [044](<practices/044 --- circuit_breaker>) | P1 | Circuit breaker | Closed/open/half-open states, failure thresholds, reset timeout. | 40–60 min | [D05](#d05--typestate-job-lifecycle) |
| [041](<practices/041 --- length_prefixed_tcp_framing>) | P1 | Length-prefixed TCP framing | Partial reads/writes, malformed frames before a full server. | 45–60 min | [X01](#x01--borrow-checker-archaeology) |
| [042](<practices/042 --- retry_backoff_jitter>) | P1 | Retry with backoff and jitter | Bound attempts, classify retryable errors, inject delays, add cancellation; `FnMut` vs `FnOnce`. | 30–45 min | [W11](#w11--fn-fnmut-fnonce-move), [S09](#s09--tokio-tasks-spawn-join-select) |
| [021](<practices/021 --- ttl_kv_store>) | P1 | TTL key-value store | get/set/delete + expiry with a deterministic clock; add snapshots later. | 40–60 min | [S07](#s07--generic-cache-and-coherence) |
| [020](<practices/020 --- ring_buffer>) | P1 | Ring buffer | Fixed capacity, wraparound/overwrite semantics; blocking mode as an extension. | 30–45 min | [D02](#d02--thread-pool-with-graceful-shutdown) |
| [026](<practices/026 --- merge_k_sorted_streams>) | P1 | Merge k sorted streams | `BinaryHeap`, custom ordering, empty streams, complexity. | 30–45 min | [W10](#w10--iterator-laziness-and-its-cost) |
| [032](<practices/032 --- producer_consumer>) | P1 | Producer–consumer system | One producer, many consumers; channels, data-race avoidance, graceful shutdown. | 40–60 min | [S04](#s04--bounded-blocking-queue-with-condvar), [X04](#x04--deadlock-and-poisoning-lab) |
| [029](<practices/029 --- threadsafe_counter>) | P1 | Thread-safe counter | `Arc` + `AtomicUsize` vs `Mutex`; contention discussion. | 20–30 min | [S08](#s08--arcmutex-vs-arcatomic-vs-rwlock-measured), [X03](#x03--contention-migration-with-measurements) |
| [033](<practices/033 --- simple_logger>) | P1 | Simple logger | Log-level enum, thread-safe, stdout; enum design + trait impls. | 30–45 min | [S01](#s01--newtype-display-fromstr) |
| [038](<practices/038 --- consistent_hashing_ring>) | P2 | Consistent hashing ring | Virtual nodes, deterministic placement, node add/remove. | 40–60 min | [S08](#s08--arcmutex-vs-arcatomic-vs-rwlock-measured) |
| [035](<practices/035 --- timer_heap_scheduler>) | P2 | Timer heap / scheduler | Min-heap schedule/cancel/expire; time handling, priority-queue usage. | 45–60 min | [D04](#d04--graceful-shutdown-service) |
| [034](<practices/034 --- event_bus_observer>) | P2 | Event bus / observer | subscribe/unsubscribe/publish; trait bounds, `Arc`, thread safety. | 40–60 min | [S06](#s06--trait-object-plugin-registry) |
| [048](<practices/048 --- lockfree_spsc_queue>) | P2 | Lock-free SPSC queue | Atomics, memory ordering, `Send`/`Sync`; attempt after the blocking queue. | 60+ min | [X02](#x02--spsc-ring-buffer-with-atomics), [X06](#x06--miri-deep-dive-nightly) |
| [037](<practices/037 --- metrics_collector>) | P2 | Metrics collector | Counters/gauges/histogram; data modeling, concurrency, API design. | 30–45 min | [D11](#d11--tracing-and-metrics-retrofit), [S08](#s08--arcmutex-vs-arcatomic-vs-rwlock-measured) |
| [022](<practices/022 --- generic_cache_with_expiration>) | P2 | Generic cache with expiration | Keyed `K, V` with TTL; trait bounds; background cleanup thread. | 40–60 min | [S07](#s07--generic-cache-and-coherence) |
| [036](<practices/036 --- debouncer>) | P2 | Debouncer | Rapid events → process the last after a delay; threading, timing, channel coordination. | 30–45 min | [X05](#x05--async-traps-lab) |
| [028](<practices/028 --- deduplicator_bounded_memory>) | P2 | Deduplicator with bounded memory | Stream dedupe within a memory bound; hashing tradeoffs, Bloom-filter discussion. | 30–45 min | [P03](#p03--quickcheck-and-fuzzing) |
| [049](<practices/049 --- safe_wrapper_over_ffi>) | P2 | Safe wrapper around unsafe API | Encapsulate raw-pointer usage; soundness boundary, docs, justify `unsafe`. | 30–45 min | [D06](#d06--sound-unsafe-wrapper), [X07](#x07--ffi-boundary), [X10](#x10--cross-platform-split), [P04](#p04--windows-and-unsafe-deep-dive--p3-optional) |
| [014](<practices/014 --- interior_mutability_cache>) | P2 | Interior-mutability cache | `LazyCache<T>::get_or_init`; `RefCell` vs `Mutex` vs `OnceCell`. | 30–45 min | [W06](#w06--stack-heap-box-rcrefcell) |
| [011](<practices/011 --- text_index_lifetimes>) | P2 | Borrowing text index (lifetimes) | `WordIndex<'a>`; explicit lifetimes, `&str` slicing, zero-copy design. | 40–60 min | [W04](#w04--aliasing-xor-mutation-nll), [W05](#w05--lifetimes-elision-and-a-borrowing-struct), [X01](#x01--borrow-checker-archaeology) |

### B. Rust language, async & backend drills

| # | P | Exercise | Scope / senior signal | Time | Drills |
|---|----|----------|----------------------|------|--------|
| [056](<practices/056 --- jwt_auth>) | P0 | JWT authentication with Axum | Login, token validation, protected endpoint via a JWT crate; request extensions, secret handling, expiration/clock skew. | 45–60 min | [P05](#p05--axum-versus-actix-bake-off) |
| [055](<practices/055 --- crud_endpoint>) | P0 | CRUD endpoint with Axum | Routing, request validation, shared state (`Arc`), status codes, tests. | 40–60 min | [D09](#d09--axum-crud-extractors-tower-tests) |
| [057](<practices/057 --- sql_backend_endpoint>) | P0 | PostgreSQL-backed endpoint | SQLx (or the target-job framework); parameterised queries, error mapping. | 45–60 min | [D10](#d10--sqlx-layer-with-a-transaction) |
| [054](<practices/054 --- simple_router>) | P0 | Simple router | Match request path to handler (`GET /users/:id`); pattern matching, routing vs handling separation. | 30–45 min | [D09](#d09--axum-crud-extractors-tower-tests), [P05](#p05--axum-versus-actix-bake-off) |
| [010](<practices/010 --- newtype_and_tryfrom>) | P1 | Custom error type and conversions | `Result`, `?`, domain errors, `TryFrom`, mapping errors to HTTP responses. | 30–45 min | [S01](#s01--newtype-display-fromstr), [S02](#s02--error-enum-with-thiserror-and-a-source-chain), [X09](#x09--error-strategy-refactor) |
| [059](<practices/059 --- typestate_state_machine>) | P1 | Typestate / enum state machine | Model valid transitions (e.g. a backup-job lifecycle). | 30–45 min | [S12](#s12--typestate-builder-with-phantomdata), [D05](#d05--typestate-job-lifecycle) |
| [045](<practices/045 --- parallel_file_scanner>) | P1 | Parallel file scanner | `rayon`, error aggregation, performance with a small initial scope. | 40–60 min | [D13](#d13--benchmarking-dispatch-cost-and-an-allocation-hotspot) |
| [060](<practices/060 --- trait_object_plugin_system>) | P1 | Trait-object plugin system | `dyn Trait`, object safety, ownership, error types. | 40–60 min | [W08](#w08--traits-associated-types-object-safety), [S06](#s06--trait-object-plugin-registry) |
| [050](<practices/050 --- async_worker_pool>) | P1 | Async worker pool | Bounded work, shutdown/cancellation, error propagation. | 45–60 min | [S09](#s09--tokio-tasks-spawn-join-select), [D03](#d03--tokio-joinset-backpressure-cancellation) |
| [051](<practices/051 --- async_job_runner_tokio>) | P1 | Async job runner (Tokio) | Bounded concurrency via `Semaphore`; `Send` across await points. | 45–60 min | [S09](#s09--tokio-tasks-spawn-join-select), [S10](#s10--send-boundaries-and-guards-across-await), [X05](#x05--async-traps-lab) |
| [052](<practices/052 --- graceful_shutdown_service>) | P1 | Graceful shutdown worker system | Channel-closing semantics, `JoinHandle`, `Drop`, cancellation. | 45–60 min | [D04](#d04--graceful-shutdown-service), [S10](#s10--send-boundaries-and-guards-across-await) |
| [058](<practices/058 --- repository_dependency_injection>) | P1 | Repository trait with dependency injection | `Arc<dyn UserRepository + Send + Sync>`, mock impl; inversion of control. | 40–60 min | [S06](#s06--trait-object-plugin-registry) |
| [047](<practices/047 --- http_client_abstraction>) | P1 | HTTP client abstraction | `trait HttpClient` + mock; dependency inversion, testability. | 30–45 min | [S06](#s06--trait-object-plugin-registry) |
| [046](<practices/046 --- versioned_api_payload>) | P1 | Versioned API payload handling | `enum CreateUserRequest { V1, V2 }` → unified domain; enum modeling, backward compatibility. | 40–60 min | [S06](#s06--trait-object-plugin-registry) |
| [018](<practices/018 --- expression_evaluator>) | P1 | Expression evaluator | Evaluate `"3 + 4 * 2"`; tokenization vs evaluation, stack modeling, errors. | 45–60 min | [W10](#w10--iterator-laziness-and-its-cost) |
| [013](<practices/013 --- iterator_adapter_lifetimes>) | P2 | Iterator adapter with lifetimes | Implement one adapter (`window`/`dedup`), not a whole iterator library. | 30–45 min | [W11](#w11--fn-fnmut-fnonce-move), [S05](#s05--iterator-adapter-with-lifetimes), [X01](#x01--borrow-checker-archaeology) |
| [012](<practices/012 --- custom_iterator>) | P2 | Custom iterator implementation | Implement `Iterator` (e.g. `EvenNumbers`); state ownership, lifetimes if borrowing. | 30–45 min | [W07](#w07--generics-impl-trait-closures-as-parameters), [S05](#s05--iterator-adapter-with-lifetimes) |
| [009](<practices/009 --- zero_copy_csv_parser>) | P2 | Zero-copy CSV line parser | `parse_line(&str) -> Result<Vec<&str>, ParseError>`; slicing, lifetimes, malformed input. | 30–45 min | [S03](#s03--zero-copy-line-parser), [W02](#w02--str-string-cow-utf-8) |
| [015](<practices/015 --- shared_state_primitives>) | P2 | Shared-state primitives | Choosing `Rc`/`RefCell` vs `Arc`/`Mutex`; reimplementing std types unnecessary. | 30–45 min | [S08](#s08--arcmutex-vs-arcatomic-vs-rwlock-measured), [W06](#w06--stack-heap-box-rcrefcell) |
| [061](<practices/061 --- ddd_domain_module>) | P2 | Small domain-driven module | `Order`/`OrderItem`/status transitions; valid transitions, module boundaries. | 40–60 min | [W12](#w12--modules-visibility-re-exports) |
| [017](<practices/017 --- miri_and_clippy_lab>) | P2 | Miri / clippy debugging | Diagnose a concrete issue rather than only clearing warnings. | 30–45 min | [W14](#w14--clippy-fmt-miri-audit--the-tool-gauntlet), [X06](#x06--miri-deep-dive-nightly) |
| [053](<practices/053 --- mini_async_executor>) | P3 | Mini async executor | Runtime internals; defer unless targeting runtime/infrastructure work. | 60+ min | [P01](#p01--mini-async-executor), [X08](#x08--tokio-internals) |
| [016](<practices/016 --- config_loader>) | P2 | Config loader with precedence | `--config`, `--port`, counted `-v`; flag > env > file, with a test per layer. | 30–45 min | [D12](#d12--clap-cli-with-config-precedence) |
| [062](<practices/062 --- tcp_mailbox_server>) | P2 | TCP mailbox server | Concurrent clients, a shared queue behind a `Mutex`, per-connection threads, graceful shutdown on disconnect; where a real server would split read/write halves. | 45–60 min | [X01](#x01--borrow-checker-archaeology) |

### C. Algorithms & data structures

| # | P | Exercise | Scope / senior signal | Time | Drills |
|---|----|----------|----------------------|------|--------|
| [023](<practices/023 --- streaming_median>) | P1 | Streaming median | Two heaps; complexity analysis; ownership modeling. | 30–45 min | [D01](#d01--unsafe-free-o1-lru) |
| [024](<practices/024 --- binary_search_tree>) | P1 | Generic binary search tree | insert/contains/inorder iterator; `Option<Box<Node<T>>>`, generics with `Ord`. | 45–60 min | [S05](#s05--iterator-adapter-with-lifetimes) |
| [027](<practices/027 --- graph_bfs_dfs>) | P2 | Graph with BFS and DFS | Adjacency list; borrowing with graph structures, visited tracking. | 30–45 min | [X01](#x01--borrow-checker-archaeology) |
| [025](<practices/025 --- top_k_frequent>) | P2 | Top-K frequent elements | `BinaryHeap`, complexity. | 30–45 min | [W10](#w10--iterator-laziness-and-its-cost) |
| [001](<practices/001 --- fizzbuzz>) | P2 | Warm-up: FizzBuzz | Divisibility, `match` on tuples, no allocation in the hot path. | 15–30 min | [W01](#w01--scalars-shadowing-overflow) |
| [002](<practices/002 --- reverse_string>) | P2 | Warm-up: reverse a string | `chars` vs bytes, UTF-8, `Cow`, in-place swap on `Vec<u8>`. | 15–30 min | [W02](#w02--str-string-cow-utf-8) |
| [003](<practices/003 --- vowel_counter>) | P2 | Warm-up: count vowels | Iterators, `matches!`, byte vs char semantics. | 15–30 min | [W02](#w02--str-string-cow-utf-8) |
| [004](<practices/004 --- max_value>) | P2 | Warm-up: max of a slice | No indexing, `Option` return, empty-slice contract. | 15–30 min | [W10](#w10--iterator-laziness-and-its-cost) |
| [005](<practices/005 --- palindrome_check>) | P2 | Warm-up: palindrome | Two pointers, `chars().rev()`, Unicode caveats. | 15–30 min | [W02](#w02--str-string-cow-utf-8) |
| [006](<practices/006 --- prime_check>) | P2 | Warm-up: prime check | `sqrt` bound, overflow at `i * i`, early exit. | 15–30 min | [W01](#w01--scalars-shadowing-overflow) |
| [007](<practices/007 --- fibonacci>) | P2 | Warm-up: fibonacci | Iteration vs memoisation, `u64` overflow, recursion depth. | 15–30 min | [W01](#w01--scalars-shadowing-overflow) |
| [008](<practices/008 --- two_sum>) | P2 | Warm-up: two-sum indices | `HashMap` vs sort+two-pointer, duplicate keys, one-pass. | 15–30 min | [W10](#w10--iterator-laziness-and-its-cost) |

### D. Suggested first pass

> **JWT authentication with Axum → CRUD API with Axum → PostgreSQL endpoint →
> streaming/zero-copy parser → bounded async worker → typestate / backup-job state machine.**

Ordered starting point (six Rust exercises). Time-box each to **45–60 minutes**; keep
advanced topics (mini async executor, lock-free queues) for separate learning sessions. In
ladder numbers that is **056 → 055 → 057 → 009 → 050 → 059**; it skips T0–T2, so pair it
with the warm-ups you actually fail.

### E. Follow-ups by target role

| Target role | Recommended follow-ups |
|-------------|------------------------|
| Rust backend | Idempotent endpoint, pagination, middleware, database transactions, resilient HTTP client. |
| Systems / infrastructure | TCP framing, circuit breaker, rate limiter, TTL store, custom allocators. |
| Distributed systems | Consistent hashing, event processing, retries, timer scheduling. |

> **Rust backend gap to cover explicitly:** idempotency, pagination, middleware, database
> transactions, and resilient downstream HTTP clients.

> The theory-fixation rows that once sat at the end of table B were not artefacts; they live
> only in §5 (W03–W05, W08, S02, S06, S09, X05, X06, X09, S11, D13). The old catalogue also
> carried a P3 "unsafe SPSC queue" beside the P2 "lock-free SPSC queue" — the same artefact
> at two levels, so both are **048**: implement it with atomics first, then rewrite the ring
> with raw pointers and `unsafe impl Send`.

## 5. Theory drills

The exercise catalogue is interview-shaped, so it does not by itself guarantee that every
refresher chapter has been *retrieved* from memory. The 55 drills here close that gap: each
targets an `refreshers/` chapter, fits a block you can actually find in a day, and ends in a
failure you must explain.

- **55 drills** over five blocks — W (14 × 15 min), S (12 × 30 min), D (14 × 45–60 min),
  X (10 × 60–90 min), P (5 × 90+ min) — ≈40 focused hours in total.
- **One row per Refreshers entry**: 22 numbered chapters, `_rust_review.rs`, four
  `examples/` files, `modules/` and `play/` = 29 rows in the coverage matrix.
- Every drill runs the same five-step ladder: recall, build, **break**, explain,
  productionise. The break step is where the learning is; a green build alone proves nothing.
- A **20-hour P0/P1 route** exists for weeks when the full track does not fit, and the
  six-week schedule is keyed to the plan's day numbers in §6 without renumbering.
- Chapters 16 and 21 are extended beyond their text (a *fallible* typestate transition;
  `JoinSet` and cancellation tokens), and chapter 14's quickcheck/criterion coverage is
  drilled until shrinking and `black_box` discipline become habits rather than mentions.
- Everything here is **stable Rust, edition 2024**, `cargo` + `rustc` only. Drills that need
  extra crates (tokio, axum, sqlx, clap, tracing) say so; the few that need a nightly
  toolchain (`cargo miri`) are marked **nightly** and carry a stable substitute.

Start with the drill that matches the exercise you just failed: an E0502 during the LRU means
W04, an `IntoResponse` detour in the CRUD endpoint means D09. Each drill's **Break** step is
the interview question you did not want to be asked.

### How to practise — the fixation ladder

Run every drill in the same five steps. The point is **recall before reference**:
if you open the Refreshers file first, you are reading, not fixating.

| Step | Budget | What you do |
|------|--------|-------------|
| 1. Recall | first 5 min | Write the signature, the rule, or the answer from memory. `refreshers` stays closed. |
| 2. Build | bulk of the block | Write the code the drill asks for. `cargo clippy -- -D warnings` must pass. |
| 3. Break | last 5 min | Trigger the failure the chapter warns about — move after use, aliasing bug, `!Send` leak, deadlock, UB under Miri. Keep the diagnostic. |
| 4. Explain | 5 min, out loud | Semantics, complexity, guarantee, tradeoff — as if asked in a review. |
| 5. Productionise | 2 min note | One line: what would change in real code, and what you would monitor. |

Rules of the ladder:

- **Close `refreshers` first**, then diff against it at the end. Differences are
  the actual study material.
- Every drill ends in **something that runs** — a `#[test]` or a `main` with assertions.
- In Rust the "Break" step is usually a **compile error**: prefer the version the borrow
  checker or trait solver rejects, and paste the error code (E0382, E0502, E0499, E0038,
  E0373, E0597). Only `unsafe`/concurrency drills need a runtime failure.
- "Break" steps that are UB go behind `cargo +nightly miri test` (nightly) and a comment;
  the stable substitute is `--release` plus a written explanation of what you cannot see.
- One line per drill in a log file: date, drill ID, what surprised you, re-run date.
- Re-run the same drill **unaided at D+2 and D+7**. Fixation is spacing, not volume.

### Coverage matrix

`Status` is relative to the pre-existing catalogue: `covered` = [the catalogue](#4-the-catalogue)
already exercises it; `drill` = this file adds it; `P3 optional` = deliberately deferred.

#### Chapters 00–11

| Chapter | Topic | Drill(s) | Status |
|---------|-------|----------|--------|
| `00_basics.rs` | `let`/`mut`/shadowing, scalars, tuples/arrays, `&str` vs `String`, casts, ranges, `if`/`match`/loops | W01, W02, S01 | drill (was uncovered) |
| `01_ownership.rs` | moves, `Copy`/`Clone`, borrow rules, NLL, lifetimes, structs holding references, slices | W03, W04, W05, X01 | drill (was partial) |
| `02_stdlib_basics.rs` | `Vec`, `String`, `HashMap`/`BTreeMap`, `Option`/`Result`, formatting | W02, S03, S07, D01 | covered (LRU, TTL) + drill |
| `03_memory_types.rs` | stack vs heap, `Box`/`Rc`/`RefCell`/`Arc`, size/alignment, `Drop`, niche optimisation | W06, D06, X01, P04 | drill (was partial) |
| `04_functions.rs` | signatures, generics, closures as parameters, `impl Trait`, diverging fns, `const fn` | W07 | drill (was uncovered) |
| `05_traits_generics.rs` | traits, default methods, bounds, associated types, `dyn Trait`, derive, blanket impls | W08, S01, S06, S07 | covered (plugin row) + drill |
| `06_error_handling.rs` | `Option`/`Result`, `?`, custom errors, `From`, panic vs `Result` | W09, D05, X09 | covered (custom error) + drill |
| `07_concurrency.rs` | threads, `Arc`/`Mutex`, `Condvar`, `Barrier`, `RwLock`, atomics + orderings, `Send`/`Sync` | S04, S08, D02, X02, X03, X04 | covered (queue, counter, pool) + drill |
| `08_async.rs` | futures, `async`/`await`, `Pin`, tokio tasks, channels | S09, S10, X05, P01 | covered (async worker) + drill |
| `09_iter_closures.rs` | `Iterator`, adapters/consumers, laziness, `Fn`/`FnMut`/`FnOnce`, capture | W10, W11, S03, S05, D13 | covered (adapter, `custom_iter`) + drill |
| `10_tools.rs` | cargo, features, profiles, clippy, fmt, doc, test, bench | W13, W14 | drill (was tangential) |
| `11_unsafe.rs` | raw pointers, `unsafe fn`/`trait`, `MaybeUninit`, `transmute`, `Pin`, FFI, soundness | W14, D06, X02, X06, X07, X10, P04 | drill (was partial) |

#### Chapters 12–21 and extras

| Chapter | Topic | Drill(s) | Status |
|---------|-------|----------|--------|
| `12_macros.rs` | `macro_rules!`, repetition, hygiene, proc macros (derive/attribute/function-like) | D07, D08, P02 | drill (was uncovered) |
| `13_web_frameworks.rs` | axum/actix, routing, extractors, state, tower middleware, `IntoResponse` | D09, P05 | covered (routers, JWT, CRUD) + drill |
| `14_advanced_testing.rs` | unit/integration/doc tests, quickcheck, criterion, mockall, coverage, fuzz | S11, D13, P03 | covered (unit tests) + drill |
| `15_error_handling_strategies.rs` | `thiserror` vs `anyhow`, domain enums, context, HTTP mapping, panic policy | S02, X09 | drill (was partial) |
| `16_design_patterns.rs` | newtype, builder, `PhantomData`, visitor/observer/command via `dyn`, RAII guards | S06, S12, D01, D05 | drill (was partial) |
| `17_database_integration.rs` | sqlx/diesel, pooling, transactions, migrations, compile-time-checked queries | D10 | covered (PostgreSQL row) + drill |
| `18_observability.rs` | `log`/`env_logger`, `tracing` spans, `#[instrument]`, metrics, health | D11 | drill (was uncovered) |
| `19_deployment_production.rs` | release profile, musl static build, Docker, config, health, graceful shutdown | D04, D14, X07, X10 | drill (was uncovered) |
| `20_cli_applications.rs` | `clap` derive, subcommands, config precedence, exit codes, streams | D12 | drill (was uncovered) |
| `21_tokio_deep_dive.rs` | runtime `Builder`, `select!`, `spawn_blocking`, timers, channels, `JoinHandle` | S09, S10, D03, D04, X05, X08, P01 | drill (was tangential) |
| `_rust_review.rs` | question bank §0a–0i: `Send`/`Sync`, `Arc`/`Mutex`/atomics, `Box`/`Rc`/`Cow`, traits, errors, async, tokio, channels | W03, S10, X02 | covered (review bank) |
| `examples/axum.rs` | axum router, extractors, responses | D09, P05 | covered (routers) + drill |
| `examples/actix-web.rs` | actix-web handlers, state, extractors | P05 | drill (was uncovered) |
| `examples/async.rs` | async tasks, runtime, channels | S09, X05 | drill (was uncovered) |
| `examples/ffi.rs` | `extern "C"`, `#[no_mangle]`, `*mut c_char`, manual free | X07 | drill (was uncovered) |
| `modules/` | `lib.rs`, `mod` tree, `pub`/`pub(crate)`, `pub use` re-exports | W12 | drill (was uncovered) |
| `play/` | scratch crate for experiments: dependency graph, `cargo tree -d` | W13 | tooling only |

**Coverage check:** 22 numbered chapters + `_rust_review.rs` + four `examples/` files +
`modules/` + `play/` = 29 entries, 29 rows above. No chapter is left without an exercise.

### Block overview

One table for the five blocks: how long a drill in it takes, how many there are, what
they add up to, which refresher chapters they reach, and what the block is for.

| Block | Length | Drills | Total | Chapters | Why it earns its time |
|-------|--------|--------|-------|----------|-----------------------|
| **W** warm-up | 15 min | 14 (W01–W14) | 3.5 h | 00–11 | Semantics you must recall without an editor: overflow, UTF-8, moves, NLL, elision, `Fn` traits, modules, features. |
| **S** standard | 30 min | 12 (S01–S12) | 6 h | 00–16, 21 | One utility per chapter: newtype, `thiserror`, zero-copy parser, `Condvar` queue, plugin registry, typestate. |
| **D** deep | 45–60 min | 14 (D01–D14) | ~13 h | 02–21 | Two chapters per artefact: unsafe-free LRU, thread pool, `JoinSet`, graceful shutdown, `MaybeUninit`, `macro_rules!`, SQLx, tracing, Docker. |
| **X** systems | 60–90 min | 10 (X01–X10) | ~12 h | 01–21 | Only learnable by running: four ownership designs, SPSC atomics, contention, deadlock, async traps, Miri, FFI, cross-platform. |
| **P** peripheral | 90+ min | 5 (P01–P05) | ~7.5 h | 03–21 | Executor internals, proc macros, fuzzing, Windows `unsafe`, axum vs actix — P2/P3. |

Full coverage ≈ **40 focused hours**. The [`20-hour route`](#20-hour-route-p0p1-only) below
covers the highest-signal half.


### W — Warm-up blocks (15 minutes)

#### W01 · Scalars, shadowing, overflow
*[`00_basics.rs`](refreshers/00_basics.rs) · 15 min*

- **Build:** a table of every scalar width (`i8`…`u128`, `f32`/`f64`, `bool`, `char`)
  using `size_of`, `MIN` and `MAX`; a shadowing chain that changes type
  (`let x = "42"; let x: u32 = x.parse().unwrap();`); `wrap_add_u8(a, b)` via
  `wrapping_add`; a second function via `checked_add` returning `Option<u8>`.
- **Break:** `let n: u8 = 300;` (E0308, literal out of range); `255u8 + 1` panics with
  `attempt to add with overflow` in debug and silently wraps under `--release`;
  `3.9_f64 as i32` truncates to 3 while `3.9_f64.round() as i32` is 4.
- **Explain:** why overflow behaviour differs by profile (`overflow-checks`,
  `debug-assertions`), what `as` silently does that `TryFrom` refuses, and why
  shadowing is not mutation.
- **Done when:** the four-family table (`wrapping_*`, `checked_*`, `saturating_*`,
  `overflowing_*`) records the same `255 + 1` four different ways.

#### W02 · `&str`, `String`, `Cow`, UTF-8
*[`00_basics.rs`](refreshers/00_basics.rs) ·
[`02_stdlib_basics.rs`](refreshers/02_stdlib_basics.rs) · 15 min*

- **Build:** `fn normalize(input: &str) -> Cow<'_, str>` that returns `Borrowed` when
  the input is already lowercase and `Owned` otherwise; a table of `bytes()`,
  `chars()` and `char_indices()` counts for `"naive"`, `"naïve"`, `"日本語"` and an emoji.
- **Break:** `s[0]` on a `String` (E0277, no `Index<usize>` implementation);
  `&s[0..1]` on `"é"` panics with `byte index 1 is not a char boundary`;
  `s.len() != s.chars().count()` in your own printed table.
- **Explain:** what UTF-8 guarantees, why `len()` counts bytes, when `Cow` saves an
  allocation and when it does not (`to_lowercase` allocates regardless).
- **Done when:** you have observed a `Cow::Borrowed` return and quoted the panic.

#### W03 · Moves, `Copy`, `Clone`
*[`01_ownership.rs`](refreshers/01_ownership.rs) · 15 min*

- **Build:** `takes_ownership(String)`, `takes_borrow(&String)`,
  `returns_owned(String) -> String`; a `#[derive(Copy, Clone)] struct Meters(u32)`
  passed by value twice; a `Vec<String>` consumed with `into_iter()` in a loop.
- **Break:** use a `String` after passing it by value (E0382 `borrow of moved value`);
  `#[derive(Copy)]` on a struct holding a `String` (E0204); move the same value inside a
  loop body twice, so the second iteration fails to compile.
- **Explain:** what a move is at the ABI level (bytes copied, source binding invalidated,
  no destructor at the source site), why `Copy` and `Drop` are mutually exclusive, and
  why `Clone` is explicit rather than implicit.
- **Done when:** the E0382 message is pasted next to the `help: consider cloning`
  suggestion, and you can say why accepting that suggestion would be the wrong fix here.

#### W04 · Aliasing XOR mutation, NLL
*[`01_ownership.rs`](refreshers/01_ownership.rs) · 15 min*

- **Build:** `fn drain_sum(v: &mut Vec<i64>) -> i64` that sums then clears; a case
  needing two mutable halves via `split_at_mut`; an NLL example where
  `let r = &v[0]; println!("{r}"); v.push(1);` compiles because the borrow dies at the
  `println!`.
- **Break:** bind `let first = &v[0];`, call `v.push(1)`, then use `first` (E0502);
  return a reference to a function-local `String` (E0515, or a missing lifetime
  specifier when the signature suggests one).
- **Explain:** the aliasing-XOR-mutability rule, why `split_at_mut` exists when `unsafe`
  could do the same thing in one line, and how NLL changed which programs are accepted
  without changing the rule itself.
- **Done when:** both errors are recorded with the exact line that caused them, and the
  `split_at_mut` version compiles without `unsafe`.

#### W05 · Lifetimes: elision and a borrowing struct
*[`01_ownership.rs`](refreshers/01_ownership.rs) · 15 min*

- **Build:** `fn longest<'a>(x: &'a str, y: &'a str) -> &'a str`;
  `struct TextFinder<'a> { text: &'a str }` with `fn new(text: &'a str) -> Self` and
  `fn find_first(&self, keyword: &str) -> Option<&'a str>` (mirror the `011 --- text_index_lifetimes` crate);
  then write `fn first_word(s: &str) -> &str` and its full explicit expansion.
- **Break:** delete `<'a>` from the struct and read E0106; return a reference to a
  `String` created inside the function (E0515); store a `&'a str` borrowed from a
  shorter-lived `String` (E0597 `does not live long enough`).
- **Explain:** the three elision rules by name, why `'static` means "contains no
  borrows" rather than "lives forever", and that lifetimes are erased at codegen.
- **Done when:** each elision rule has one line of elided code plus its explicit form.

#### W06 · Stack, heap, `Box`, `Rc<RefCell>`
*[`03_memory_types.rs`](refreshers/03_memory_types.rs) · 15 min*

- **Build:** a recursive `enum List { Nil, Cons(i32, Box<List>) }`;
  `Rc<RefCell<Vec<i32>>>` shared by two owners, printing `Rc::strong_count` before and
  after a clone; a `size_of` table for `Option<Box<Node>>`, `Option<&Node>`, `(u8, u64)`
  and a `#[repr(C)]` struct.
- **Break:** build an `Rc` cycle (two `Rc<RefCell<Node>>` pointing at each other) and
  show `strong_count == 2` with no `Drop` ever running; fix it with `Weak` +
  `upgrade()`. Also call `borrow_mut()` twice and read the `BorrowMutError` panic.
- **Explain:** what lives on the stack vs the heap for each type, why
  `Option<Box<T>>` is pointer-sized (niche optimisation), and how `RefCell` moves a
  borrow error from compile time to run time.
- **Done when:** the cycle leaks, the `Weak` version prints the expected drop order, and
  the size table is in your notes.

#### W07 · Generics, `impl Trait`, closures as parameters
*[`04_functions.rs`](refreshers/04_functions.rs) · 15 min*

- **Build:** `fn largest<T: PartialOrd + Copy>(items: &[T]) -> Option<T>`;
  `fn apply(f: impl Fn(i32) -> i32, x: i32) -> i32` and the `&dyn Fn(i32) -> i32` twin;
  `fn evens(limit: u32) -> impl Iterator<Item = u32>`; a `const fn` computing a table size.
- **Break:** return two *different* concrete types from two `return` statements in one
  `impl Trait`-returning function (E0308 — RPIT is one hidden type); pass a capturing
  closure where `fn(i32) -> i32` is required (E0308 — closures are not fn pointers).
- **Explain:** monomorphisation vs vtable dispatch, why `impl Trait` in return position
  is opaque but unboxed, and why a closure that captures can never coerce to `fn`.
- **Done when:** both errors are captured, and
  `cargo rustc --release -- --emit=llvm-ir` shows two monomorphised copies of `largest`.

#### W08 · Traits, associated types, object safety
*[`05_traits_generics.rs`](refreshers/05_traits_generics.rs) · 15 min*

- **Build:** a `Shape` trait with a required `area` and a default `describe`; an
  `Iterator`-style trait with an associated type next to the same trait with a generic
  parameter; `Vec<Box<dyn Shape>>` called through the vtable; a blanket
  `impl<T: std::fmt::Display> Describe for T`.
- **Break:** add `fn clone_box(&self) -> Self` (or a generic method) to `Shape` and read
  E0038 `the trait cannot be made into an object`; call a `dyn` method that requires
  `Self: Sized` without the bound.
- **Explain:** the object-safety rules (no `Self` return, no generic methods,
  `where Self: Sized` as the documented escape hatch), and when generics beat `dyn`
  (perf, static dispatch) versus when only `dyn` works (heterogeneous collections).
- **Done when:** E0038 is quoted and the `where Self: Sized` fix sits next to it.

#### W09 · `Option`, `Result`, `?` desugaring
*[`06_error_handling.rs`](refreshers/06_error_handling.rs) · 15 min*

- **Build:** `fn parse_pair(s: &str) -> Result<(u32, u32), PairError>` with
  `PairError: From<ParseIntError>`; a `?` chain over three calls; a
  `let Some(x) = opt else { return None };`; `.map`/`.and_then`/`.unwrap_or_else` applied
  to the same `Option` three times.
- **Break:** use `?` in a function returning a different error type with no `From` impl
  (E0277); `.unwrap()` on the `Err` path and read the panic message plus the
  `RUST_BACKTRACE=1` hint; use `?` in a `fn` returning `()` (E0308).
- **Explain:** the exact desugaring of `?` (`match` + `From::from` + early `return`), why
  `let else` flattens nested `match`es, and when `unwrap` is honest (tests, proven
  invariants) versus a latent 500.
- **Done when:** you have written the desugaring by hand and it compiles.

#### W10 · Iterator laziness and its cost
*[`09_iter_closures.rs`](refreshers/09_iter_closures.rs) · 15 min*

- **Build:** the same filter/map/sum pipeline as a `for` loop and as adapters; a custom
  adapter that bumps an `AtomicUsize` in `next()`, proving `map` runs zero times until
  consumed; `iter().filter(..).count()` vs `iter().filter(..).collect::<Vec<_>>().len()`.
- **Break:** reuse an iterator after `count()` (E0382 — `count` takes `self`); call
  `.next()` on a `map` result that was moved into `sum()`; then compare
  `flat_map`+`Result` against a `for` loop with `?` and explain the cost.
- **Explain:** what "zero-cost abstraction" actually promises (no *runtime* overhead, not
  no *compile-time* cost), which adapters fuse and which do not, and when `collect`
  is the allocation you should have avoided.
- **Done when:** a call-count table from your instrumented adapter proves laziness, and
  the E0382 on `count()` is recorded.

#### W11 · `Fn`, `FnMut`, `FnOnce`, `move`
*[`09_iter_closures.rs`](refreshers/09_iter_closures.rs) · 15 min*

- **Build:** three closures — a pure `Fn` (`|x| x + 1`), a `FnMut` counter, an `FnOnce`
  consuming a `String`; `fn call_once<F: FnOnce() -> String>(f: F) -> String`; a `move`
  closure sent to `std::thread::spawn`.
- **Break:** call an `FnOnce` closure twice (E0382 `use of moved value`); return a
  closure that borrows a local without `move` (E0373 `closure may outlive the current
  function`).
- **Explain:** how capture analysis picks the weakest of the three traits, why `move`
  relocates the captured values yet the closure can still be `FnMut`, and the call-site
  cost of `dyn Fn` versus a generic `F`.
- **Done when:** all three traits are written for the same closure and both errors are
  pasted with their codes.

#### W12 · Modules, visibility, re-exports
*[`modules/`](refreshers/modules) · 15 min*

- **Build:** recreate the `modules/` layout — a crate root with `pub mod network;` and
  `pub mod utils;`, a `network/mod.rs` holding `pub mod client;`, an inline
  `pub mod server` and a `pub use client::Client;`, a `pub use utils::format_data;` at the
  root so the public path is `mylib::Client`, plus a private `mod internal` exposing a
  `pub(crate)` helper; then run `cargo doc --no-deps` and read the generated API tree.
- **Break:** drop the `pub` from `pub use client::Client;` and call `Client` from outside
  the module (E0603 `module is private`); then, in a scratch copy, delete `pub mod utils;`
  *and* every `utils::` reference and observe that the compiler says nothing at all about
  the orphaned `utils.rs` — the lesson is that silence, not an error message.
- **Explain:** why the module tree is independent of the file tree (`mod.rs` vs
  `network.rs` + `network/`), what `pub use` buys for semver stability, and when
  `pub(crate)` beats `pub`.
- **Done when:** the doc tree shows exactly the public surface you intended.

#### W13 · Cargo features, profiles, dependency graph
*[`10_tools.rs`](refreshers/10_tools.rs) · [`play/`](refreshers/play) · 15 min*

- **Build:** a crate with `[features] default = ["fast"]`, `fast = []`,
  `extra = ["dep:serde"]` and `#[cfg(feature = "extra")]` code; build with
  `--no-default-features` and `--all-features`, and diff `cargo tree -e features`; then run
  `cargo tree -d` in the real `play/` crate and explain the duplicate it already has
  (`base64` 0.22 via `reqwest` next to 0.23 via `actix-http`).
- **Break:** enable a feature that pulls a dependency you forgot to mark
  `optional = true` (resolution error); add `lto = "fat"` and `codegen-units = 1` to
  `[profile.release]` and measure the build-time and binary-size delta.
- **Explain:** why features must be *additive* (enabling one must never break another),
  why the `dep:` syntax exists, and why profile settings belong in the workspace root
  rather than in a library.
- **Done when:** both `cargo tree` outputs, the duplicate you named in `play/`, and the
  size/time delta are in your notes.

#### W14 · clippy, fmt, miri, audit — the tool gauntlet
*[`10_tools.rs`](refreshers/10_tools.rs) ·
[`11_unsafe.rs`](refreshers/11_unsafe.rs) · 15 min*

- **Build:** run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo audit` and `cargo outdated` on one existing crate; fix two real lints
  (`needless_range_loop`, `redundant_clone`) and keep the before/after diff.
- **Break:** write a three-line `unsafe` out-of-bounds read and run it under
  `cargo +nightly miri test` (nightly) to get `Undefined Behavior: pointer out of
  bounds`; stable substitute: run it under `--release` and watch the read "succeed" —
  the point being that only Miri sees it.
- **Explain:** what each tool catches that `rustc` does not — clippy (correctness and
  style lints), fmt (no semantics at all), audit (RUSTSEC advisories in the lockfile),
  outdated, Miri (UB inside `unsafe`).
- **Done when:** clippy is clean and one Miri diagnostic (or the documented stable
  substitute) is in your notes.

### S — Standard blocks (30 minutes)

#### S01 · Newtype, `Display`, `FromStr`
*[`00_basics.rs`](refreshers/00_basics.rs) ·
[`05_traits_generics.rs`](refreshers/05_traits_generics.rs) · 30 min*

- **Build:** `struct Email(String)` with a validating `TryFrom<&str>` (the `010 --- newtype_and_tryfrom`
  crate is the starting shape), `impl Display`, `impl FromStr` with a named `type Err`,
  `impl AsRef<str>`, and a test matrix of valid and invalid inputs.
- **Break:** implement `Deref<Target = String>` on it and then explain why that defeats
  the newtype (every `String` method becomes part of your API); add `#[derive(Debug)]`
  and show it leaking the raw value into logs.
- **Explain:** why `TryFrom` beats `From` for fallible conversion, why `FromStr::Err`
  should be a named type rather than `String`, and how a newtype prevents the
  argument-swap bug that two `&str` parameters invite.
- **Done when:** the crate's tests pass and your `Deref` decision is written down with a
  reason.

#### S02 · Error enum with `thiserror` and a source chain
*[`15_error_handling_strategies.rs`](refreshers/15_error_handling_strategies.rs) · 30 min*

- **Build:** a domain enum with `#[error("...")]` variants, `#[from]` for `io::Error`
  and `ParseIntError`, and one `#[source]` boxed variant; a `?` chain crossing three
  layers; then a hand-rolled version (no `thiserror`) implementing `Display` and
  `Error::source` so you see what the macro generates.
- **Break:** add `#[from]` twice for the same type (E0119 conflicting implementations);
  drop the `source` impl and show the cause chain printing as `None` in the log.
- **Explain:** `thiserror` for libraries vs `anyhow` at the binary edge, why
  `Box<dyn Error>` loses the ability to `match`, and what a caller can do with
  `source()` that it cannot do with `to_string()`.
- **Done when:** the error tree prints all three layers with `{:#}` chaining.

#### S03 · Zero-copy line parser
*[`02_stdlib_basics.rs`](refreshers/02_stdlib_basics.rs) ·
[`09_iter_closures.rs`](refreshers/09_iter_closures.rs) · 30 min*

- **Build:** the 19-line `009 --- zero_copy_csv_parser` crate already parses lazily — its 7-line
  `sum_csv_line` uses `split` + `filter` + `try_fold` — but it returns `ParseIntError`,
  skips empty fields by accident and has no field iterator. Add
  `fn fields(line: &str) -> impl Iterator<Item = &str>`, a `ParseError` enum that names the
  offending field index, and a second `Vec<&str>`-returning version for comparison; keep
  zero allocations in the iterator path.
- **Break:** return `&str` slices of a locally built `String` (E0515), then fix it by
  making the function generic over an input lifetime `<'a>`; feed `"1,,3"` (today it is
  silently skipped) and `"9223372036854775808"` (parse error: out of `i64` range) and
  `"9223372036854775807,1"` (the `acc + n` in `try_fold` panics in debug, wraps in
  release), then switch the accumulator to `checked_add` and add an `Overflow` variant.
- **Explain:** why `split` yields `&str` (borrowed, zero-copy), where zero-copy must end
  (any unescaping forces a `Cow` or `String`), and which of your two versions allocates
  per field.
- **Done when:** the iterator and `Vec` versions agree on all inputs and you can state
  their allocation difference without measuring.

#### S04 · Bounded blocking queue with `Condvar`
*[`07_concurrency.rs`](refreshers/07_concurrency.rs) · 30 min*

- **Build:** rebuild `BoundedQueue<T>` from memory — `Mutex<VecDeque<T>>` plus two
  `Condvar`s (not-full, not-empty), `push` blocking when full, `pop` blocking when empty —
  then compare with `030 --- bounded_blocking_queue`, which is the answer key. Extend it with the parts
  it lacks: `close()` waking every waiter and a `Drop` that drains.
- **Break:** replace the predicate `while` with a single `if` and demonstrate a lost
  wake-up with two consumers; lock a second mutex while holding the first and deadlock
  two threads; panic inside one thread and watch `lock()` return `Err` (poisoning).
- **Explain:** the CV protocol (`lock` → `while !pred { wait }` → mutate → `notify_all`),
  why two condvars beat one, and what `close` must do that `Drop` cannot.
- **Done when:** ten runs with 4 producers and 4 consumers lose no items, and the
  poisoning behaviour is documented.

#### S05 · Iterator adapter with lifetimes
*[`09_iter_closures.rs`](refreshers/09_iter_closures.rs) · 30 min*

- **Build:** `struct Windows<'a, T> { slice: &'a [T], size: usize }` implementing
  `Iterator<Item = &'a [T]>`, plus a `DedupBy` adapter needing
  `FnMut(&T, &T) -> bool`; give both a `size_hint` and a `Debug` impl.
- **Break:** implement `next()` via `self.slice.chunks(n).next()` and watch the borrow of
  `self` escape (E0515 / lifetime mismatch) — the fix is an index cursor plus
  `split_at`; then implement `ExactSizeIterator::len` wrongly and let a test catch it.
- **Explain:** why adapters are structs with a stored cursor, what `size_hint` is used
  for by `collect`, and why `Iterator` cannot yield references into its own state
  without a lending-iterator design.
- **Done when:** `windows(3)` over `[1, 2, 3, 4, 5, 6]` yields exactly
  `[1,2,3] [2,3,4] [3,4,5] [4,5,6]` and clippy is clean.

#### S06 · Trait-object plugin registry
*[`05_traits_generics.rs`](refreshers/05_traits_generics.rs) ·
[`16_design_patterns.rs`](refreshers/16_design_patterns.rs) · 30 min*

- **Build:** `trait Plugin { fn name(&self) -> &'static str; fn run(&self, input: &str)
  -> Result<String, PluginError>; }` and a
  `Registry { plugins: HashMap<&'static str, Box<dyn Plugin + Send + Sync>> }` with
  `register`/`get`/`run_all`; two implementations and a test that runs both.
- **Break:** give one plugin a `Cell<i32>` field and try to move the registry into a
  thread — read the `Cell<i32> cannot be shared between threads safely` error; then drop
  `Send + Sync` from the boxed type and watch the same boundary fail.
- **Explain:** why the object type must be `Box<dyn Plugin + Send + Sync>`, what `&dyn`
  costs per call, and why `HashMap<&'static str, _>` beats `HashMap<String, _>` for
  static names.
- **Done when:** two plugins run through the registry in parallel and the auto-trait
  error is quoted.

#### S07 · Generic cache and coherence
*[`02_stdlib_basics.rs`](refreshers/02_stdlib_basics.rs) ·
[`05_traits_generics.rs`](refreshers/05_traits_generics.rs) · 30 min*

- **Build:** `struct Cache<K, V> { map: HashMap<K, V>, capacity: usize }` with
  `impl<K: Eq + Hash, V> Cache<K, V>`; a `get_or_insert_with(&mut self, k: K,
  f: impl FnOnce() -> V) -> &V` that avoids a double lookup; a `V: Clone` variant that
  returns owned values next to it.
- **Break:** add `impl<T> Cache<T, T>` and read the E0119 coherence conflict with the
  blanket `impl<K, V>`, then split it into a distinct wrapper type; try to return `&V`
  from a closure that needs `&mut self` and see why the entry API exists.
- **Explain:** why the borrow checker forces a choice between returning `&V` and
  calling a `FnOnce` that could itself need the cache, and what `HashMap::entry`
  solves that `get` + `insert` does not.
- **Done when:** `get_or_insert_with` compiles without `clone()` and the coherence
  error is explained in one sentence.

#### S08 · `Arc<Mutex>` vs `Arc<Atomic>` vs `RwLock`, measured
*[`07_concurrency.rs`](refreshers/07_concurrency.rs) · 30 min*

- **Build:** the same counter as `Arc<Mutex<u64>>`, `Arc<AtomicU64>` with
  `fetch_add(1, Relaxed)`, and a read-mostly `Arc<RwLock<Vec<u64>>>`; 4 threads × 1M
  increments timed with `Instant`; a fourth version with per-thread shards summed at the
  end.
- **Break:** use `Relaxed` for a flag that publishes data and explain the resulting bug
  (then re-run with `Release`/`Acquire`); hold the mutex while calling `println!` inside
  the critical section and show throughput collapse.
- **Explain:** when a mutex's uncontended fast path is fast enough, why atomics win on
  a single counter but lose on multi-field invariants, and why `RwLock` is not
  automatically faster.
- **Done when:** a four-row table (time and ops/sec per version) plus a one-sentence
  recommendation is in your notes.

#### S09 · Tokio tasks: `spawn`, `join!`, `select!`
*[`08_async.rs`](refreshers/08_async.rs) ·
[`21_tokio_deep_dive.rs`](refreshers/21_tokio_deep_dive.rs) · 30 min*

- **Build:** a `#[tokio::main]` with three tasks — a `tokio::spawn` returning a value,
  `tokio::join!` over two futures, and a `tokio::select!` racing `sleep` against a
  channel receive; print the winning branch and cancel the loser.
- **Break:** drop a `JoinHandle` and show the task keeps running (detached); put a
  non-cancellation-safe future in a `select!` branch and lose a half-read message;
  call `block_on` inside async context (panic `Cannot start a runtime from within a
  runtime`).
- **Explain:** why `select!` takes `&mut`/`Unpin` futures, what "cancellation is
  dropping the future" implies for cleanup, and when a detached task is really a leak.
- **Done when:** the cancellation-safety finding names the specific future that was
  unsafe to cancel.

#### S10 · `Send` boundaries and guards across `.await`
*[`08_async.rs`](refreshers/08_async.rs) ·
[`_rust_review.rs`](refreshers/_rust_review.rs) §0a · 30 min*

- **Build:** a `struct Job { id: u64, payload: String }` moved onto another thread; a
  `struct NotSend { rc: Rc<u32> }` you try to send; an async fn taking
  `Arc<Mutex<Vec<u8>>>` that holds the guard only inside a scoped block.
- **Break:** hold a `std::sync::MutexGuard` across `.await` and read `future cannot be
  sent between threads safely` / `MutexGuard<'_, _> is not Send`; fix with a scope or
  `tokio::sync::Mutex`; put an `Rc` in a spawned task and read
  `Rc<u32> cannot be sent between threads safely`.
- **Explain:** why `Rc` is `!Send`, why `MutexGuard` is `!Send` (unlocking must happen
  on the locking thread), and why `tokio::sync::Mutex` is slower uncontended.
- **Done when:** both diagnostics are quoted and the guard-scoping fix is visible in the
  diff.

#### S11 · The four test kinds
*[`14_advanced_testing.rs`](refreshers/14_advanced_testing.rs) · 30 min*

- **Build:** a unit test in `#[cfg(test)] mod tests`, an integration test in
  `tests/api.rs` using only the public API, a doc test in a `///` example, and a
  `#[should_panic(expected = "...")]` test; add one `mockall` mock for a trait dependency.
- **Break:** write a test that passes for the wrong reason (asserting only `is_ok()`),
  then tighten it; make the doc test fail by omitting the `use my_crate::...` line; run
  `cargo test --doc` alone to see what you had been skipping.
- **Explain:** which harness runs where (`--lib`, `--test`, `--doc`), why integration
  tests force the API to be honest, and what a mock cannot verify (behaviour of the
  real dependency).
- **Done when:** `cargo test` runs all four kinds and each one fails once when you
  deliberately break the code.

#### S12 · Typestate builder with `PhantomData`
*[`16_design_patterns.rs`](refreshers/16_design_patterns.rs) · 30 min*

- **Build:** `struct Connection<S> { state: PhantomData<S>, host: String }` with
  `Connection<Disconnected>::connect(self) -> Result<Connection<Connected>, io::Error>`
  and `Connection<Connected>::query(&self, sql: &str)`. `16_design_patterns.rs` already
  ships the reference typestate (`HttpRequestBuilder<Stage>` with `NoUrl`/`NoMethod`); this
  drill differs in one way that matters — the transition is fallible, so the state change
  returns a `Result` and the failure path must not lose the connection.
- **Break:** call `query` on a `Connection<Disconnected>` (E0599 `no method named
  query`); add an "escape hatch" that bypasses the state and explain why that voids the
  design; add `#[must_use]` and watch the warning when a state is discarded.
- **Explain:** why typestate is a zero-cost state machine (no runtime enum), why
  `PhantomData` is required when the state exists only in the type, and where typestate
  is over-engineering (a builder with twenty fields).
- **Done when:** the invalid call fails to compile and the error names the state type.

### D — Deep blocks (45–60 minutes)

#### D01 · Unsafe-free O(1) LRU
*[`02_stdlib_basics.rs`](refreshers/02_stdlib_basics.rs) ·
[`16_design_patterns.rs`](refreshers/16_design_patterns.rs) · 45–60 min*

- **Build:** an LRU with `HashMap<K, usize>` plus an intrusive doubly linked list stored in
  a `Vec` and addressed by index (`Option<usize>` links) — O(1) `get`/`put` with no
  `unsafe` and no `linked_hash_map` (rebuild the `019 --- lru_cache` crate by hand); tests for
  eviction order, capacity 1, and repeated `get` on the same key.
- **Break:** rewrite the list with `Rc<RefCell<Node>>` and hit a double `borrow_mut`
  panic during a re-link, then leak via the `Rc` cycle; measure index version vs
  `Rc<RefCell>` in a quick loop and state the difference.
- **Explain:** why the index design is both safe and cache-friendlier, what you gave up
  (a monotonic node arena that only grows), and how `get` must mutate recency while
  still returning `&V` (the reason `get_refresh` takes `&mut self`).
- **Done when:** eviction order matches `019 --- lru_cache` and each design's tradeoff fits in one
  sentence.

#### D02 · Thread pool with graceful shutdown
*[`07_concurrency.rs`](refreshers/07_concurrency.rs) · 45–60 min*

- **Build:** `ThreadPool::execute<F: FnOnce() + Send + 'static>` over
  `mpsc::channel` + `Arc<Mutex<Receiver<Job>>>`, with `Drop` that drops the sender, joins
  every worker and cannot hang; a test submitting 100 jobs and asserting all ran via
  `Arc<AtomicUsize>` (the `031 --- thread_pool` crate is the reference).
- **Break:** drop the sender and receiver in the wrong order so workers block forever,
  and watch the hang; panic inside one job and show the pool survives (the panic is
  contained in that worker), then panic while holding the mutex and show the receiver
  is poisoned.
- **Explain:** why all three bounds (`FnOnce`, `Send`, `'static`) are required, why
  `Arc<Mutex<Receiver>>` is the classic workaround (alternatives: crossbeam's MPMC
  channel, `async_channel`), and what shutdown ordering `Drop` must respect.
- **Done when:** ten runs end cleanly with no leaked threads and the panic-in-job
  behaviour is documented.

#### D03 · Tokio `JoinSet`, backpressure, cancellation
*[`21_tokio_deep_dive.rs`](refreshers/21_tokio_deep_dive.rs) · 45–60 min*

- **Build:** a worker pool with a bounded `tokio::sync::mpsc`, a `JoinSet` of N consumer
  tasks, a `Semaphore` gating downstream calls, and a `CancellationToken` (or a `watch`
  plus `select!`) that stops intake and drains. The chapter stops at `Builder`,
  `select!` and `spawn_blocking`; `JoinSet` and cancellation tokens are your additions.
- **Break:** swap the bounded channel for `unbounded_channel`, push a million messages
  and watch memory grow; abort a task mid-write and show the partial state; forget
  `join_next()` during shutdown and show the futures never run their cleanup.
- **Explain:** how backpressure propagates from the bounded channel back to the producer,
  why `JoinSet::join_next` is how you observe panics, and the difference between `abort`
  and cooperative cancellation.
- **Done when:** every task is accounted for at shutdown and the unbounded-memory
  experiment is recorded.

#### D04 · Graceful shutdown service
*[`19_deployment_production.rs`](refreshers/19_deployment_production.rs) ·
[`21_tokio_deep_dive.rs`](refreshers/21_tokio_deep_dive.rs) · 45–60 min*

- **Build:** an axum service with a SIGTERM handler (`tokio::signal::unix` behind
  `#[cfg(unix)]`) and a `with_graceful_shutdown` future; in-flight requests drain, a
  background reaper stops, the SQL pool closes, and start/stop are logged with timestamps.
- **Break:** SIGKILL the process and show no shutdown path runs; send SIGTERM twice and
  show the second is ignored while draining; drop the reaper's `JoinHandle` and show it
  outlives shutdown.
- **Explain:** what "graceful" must guarantee (stop accepting, drain, flush), why the
  signal future must be `Send + 'static`, and how Kubernetes'
  `terminationGracePeriodSeconds` interacts with your drain timeout.
- **Done when:** a scripted run shows accepting → draining → closed in the log, in order.

#### D05 · Typestate job lifecycle
*[`16_design_patterns.rs`](refreshers/16_design_patterns.rs) ·
[`06_error_handling.rs`](refreshers/06_error_handling.rs) · 45–60 min*

- **Build:** a backup-job state machine as an enum *and* as a typestate
  (`Created → Scanning → Uploading → Verified`, plus `Failed(Error)`), with transitions
  returning `Result<Next, TransitionError>`; a `TryFrom<PersistedStatus>` for reloading a
  row, with an explicit illegal-transition error.
- **Break:** allow `Verified → Scanning` and show why that breaks idempotency; panic
  mid-upload and show the job stuck in `Uploading` with no recovery path, then add a
  persisted state plus a reconcile loop.
- **Explain:** enum state machine (runtime, data-driven) vs typestate (compile-time), why
  persisted states must be an enum with a `TryFrom`, and how to model "crashed
  mid-flight".
- **Done when:** illegal transitions fail in a test and the crash-recovery path is
  described.

#### D06 · Sound `unsafe` wrapper
*[`11_unsafe.rs`](refreshers/11_unsafe.rs) ·
[`03_memory_types.rs`](refreshers/03_memory_types.rs) · 45–60 min*

- **Build:** `SparseVec<T>` over `Box<[MaybeUninit<T>]>` plus `len`, with
  `push`/`get`/`Drop`; a `# Safety` section on every `unsafe fn`; any
  `unsafe impl Send`/`Sync` justified in a comment (the `049 --- safe_wrapper_over_ffi` crate's
  `VirtualBuffer` shows the shape).
- **Break:** drop a `T` twice (manual `drop_in_place` plus the slice's own drop); create
  two `&mut T` to the same slot via `get` and `get_unchecked_mut`; run both under
  `cargo +nightly miri test` (nightly) and collect two distinct reports.
- **Explain:** the invariant list (`len <= capacity`, `[0, len)` initialised, no aliasing
  `&mut`), why `MaybeUninit` is required for a partially initialised buffer, and what
  `unsafe impl Send` actually promises.
- **Done when:** Miri is clean on the final version and you can name the invariant each
  broken version violated.

#### D07 · `macro_rules!` with repetition and `tt` munching
*[`12_macros.rs`](refreshers/12_macros.rs) · 45–60 min*

- **Build:** `assert_between!(x, 1, 10)`, `map_of! { "a" => 1, "b" => 2 }` (repetition
  with `$(...)*`), and a `tt`-muncher parsing `sum!(1 + 2 * 3)` into a left-associative
  structure; expand with `cargo rustc -- -Zunpretty=expanded` (nightly) and read the
  output before writing your explanation.
- **Break:** reference a caller-scope identifier from inside the macro (hygiene saves
  you), then defeat it deliberately with `paste`-style name construction; capture
  `$x:expr` and use it in type position (parse error, and a lesson in what a fragment
  matcher is).
- **Explain:** `$x:expr` vs `$($t:tt)*`, what hygiene covers (values and types, not
  field names or method names from a trait), and why `macro_rules!` cannot inspect
  tokens the way a proc macro can.
- **Done when:** all three macros work and the hygiene experiment is documented.

#### D08 · A derive macro you write yourself
*[`12_macros.rs`](refreshers/12_macros.rs) · 45–60 min*

- **Build:** a two-crate workspace — `describe-macro` (`proc-macro = true`, `syn` +
  `quote`) implementing `#[derive(Describe)]` that emits
  `impl Describe for X { fn describe(&self) -> String }` from the field list — and a
  consumer crate that derives it on a struct with generics and a lifetime.
- **Break:** emit the impl without `split_for_impl()` on a generic struct (unconstrained
  generics in the expansion) and read the error pointing into *your* generated code; then
  emit a method that collides with a hand-written impl (E0592) — the "macros must not
  surprise" lesson.
- **Explain:** the `TokenStream` pipeline (`DeriveInput` → `quote!` → `TokenStream`), why
  `syn` 2.x separates `generics.split_for_impl()`, and why proc macros must live in their
  own crate.
- **Done when:** the consumer's `cargo test` exercises the derived impl and you can
  explain the E0592 collision you caused.

#### D09 · Axum CRUD, extractors, Tower tests
*[`13_web_frameworks.rs`](refreshers/13_web_frameworks.rs) · 45–60 min*

- **Build:** a `Router` with `GET/POST/PUT/DELETE`, `State<Arc<AppState>>` over a
  `Mutex<HashMap>`, `Path<u64>`, a `Json<CreateUser>` body, an `AppError` implementing
  `IntoResponse` with correct status codes, one `tower_http::trace` layer, and a
  `tower::ServiceExt::oneshot` test per route (`054 --- simple_router/axum` is the starting shape).
  `13_web_frameworks.rs` stops at routers and extractors, so the trace layer is your
  addition — `19_deployment_production.rs` shows one.
- **Break:** return `Json<Value>` with status 200 on a validation failure and show a
  client cannot distinguish success from error; post without `Content-Type` and read
  the 415; remove the state's `Clone` bound and read the extractor error.
- **Explain:** extractor ordering (the body-consuming extractor must be last), why
  `IntoResponse` is the only sensible error-mapping seam, and how `oneshot` tests avoid
  binding a socket.
- **Done when:** five route tests pass without a port and the error table
  (variant ↔ status) is written down.

#### D10 · SQLx layer with a transaction
*[`17_database_integration.rs`](refreshers/17_database_integration.rs) · 45–60 min*

- **Build:** a `SqlitePool` (or Postgres if available), a migration, `sqlx::query!` /
  `query_as!` compile-time-checked statements, a transfer running two `UPDATE`s inside
  `pool.begin()` that rolls back on error, and an error enum mapping `sqlx::Error` →
  domain error → HTTP status; `#[sqlx::test]` or an in-memory fixture.
- **Break:** make the second update fail and prove the balance is unchanged (rollback
  works); remove the `WHERE balance >= ?` guard and show a lost update with two
  concurrent transfers; change a column name and watch `cargo build` fail — that is the
  entire value of `query!`.
- **Explain:** `pool.begin()` vs `&mut *tx`, why compile-time checking needs a live
  database or `.sqlx` offline data, and what optimistic `version` columns buy over
  `SERIALIZABLE`.
- **Done when:** the rollback and lost-update experiments are both logged, and offline
  mode (`cargo sqlx prepare`) is documented.

#### D11 · `tracing` and metrics retrofit
*[`18_observability.rs`](refreshers/18_observability.rs) · 45–60 min*

- **Build:** `tracing_subscriber` with `EnvFilter`, `#[instrument(skip(state))]` on a
  handler, a `request_id` span field propagated through a middleware, a counter and a
  latency histogram (a hand-rolled `AtomicU64` histogram is fine), and a `/health` route.
- **Break:** log a token by putting `?user` in a span and showing it in the output, then
  fix with `skip` or a redacting `Debug`; emit an error event with no error field and
  show the log is useless mid-incident; collect 1k samples into a histogram with no
  buckets and show the summary is meaningless.
- **Explain:** span vs event, why `tracing` beats `log` in async code (span context
  follows the task, not the thread), what to instrument versus measure, and the
  cardinality trap in metric labels.
- **Done when:** one request produces a correlated span, a counter increment and a
  histogram observation sharing a `request_id`.

#### D12 · `clap` CLI with config precedence
*[`20_cli_applications.rs`](refreshers/20_cli_applications.rs) · 45–60 min*

- **Build:** a `clap` derive CLI with a subcommand enum (`serve`, `migrate`, `export`),
  `--config`, `--port`, counted `-v`, precedence flag > env > file (`016 --- config_loader` shows
  the file shape) > default; documented exit codes (0 ok, 1 runtime error, 2 usage);
  `--json` output for `export`.
- **Break:** make a required argument optional and let an `unwrap` panic on the `None`
  path (run with `RUST_BACKTRACE=1`), then move the check into `clap` validation;
  write the progress output to stdout and show that piping breaks the machine-readable
  stream.
- **Explain:** why precedence must be documented and tested, why `clap` exits 2 while
  your runtime errors exit 1, and what `fn main() -> anyhow::Result<()>` changes about
  the error output.
- **Done when:** a precedence test matrix and a scripted `--json` run are in your notes.

#### D13 · Benchmarking: dispatch cost and an allocation hotspot
*[`14_advanced_testing.rs`](refreshers/14_advanced_testing.rs) ·
[`09_iter_closures.rs`](refreshers/09_iter_closures.rs) · 45–60 min*

- **Build:** criterion benches comparing `fn sum_generic<I: Iterator<Item = u32>>` against
  `&mut dyn Iterator`, and `Vec<Box<dyn Fn()>>` dispatch against a generic visitor, on 1M
  items; a second bench for `push_str` in a loop versus `with_capacity`; save a baseline
  with `cargo bench -- --save-baseline before`.
- **Break:** bench in debug mode and show the numbers are meaningless; omit `black_box`
  so the optimiser deletes the work (0 ns), then add it and re-run for honest numbers.
- **Explain:** what criterion reports beyond a mean (variance, outliers, significance),
  when `dyn` dispatch is actually measurable, and how to present a benchmark in an
  interview without overclaiming.
- **Done when:** a before/after table with variance exists and you can name the
  abstraction that cost nothing measurable.

#### D14 · Deployment artefact
*[`19_deployment_production.rs`](refreshers/19_deployment_production.rs) · 45–60 min*

- **Build:** a multi-stage `Dockerfile` (`rust:1-slim` builder → `debian:bookworm-slim`
  runtime, or `cargo build --target x86_64-unknown-linux-musl` for a static binary), a
  `[profile.release]` with `lto` and `strip`, env-based config, a `/health` route, and a
  `docker run -e ... -p ...` smoke test with `curl`.
- **Break:** copy `target/` into the image and compare sizes; run as root and show `id`
  inside the container; omit `--init`/signal handling and watch SIGTERM kill the process
  before the drain completes (ties back to D04).
- **Explain:** layer caching versus build time, musl vs glibc tradeoffs (DNS and
  `getaddrinfo` behaviour, static linking caveats), and why the runtime image must not
  contain a toolchain.
- **Done when:** the image builds, answers `/health`, and its size is reported next to
  the builder image's.

### X — Systems blocks (60–90 minutes)

#### X01 · Borrow-checker archaeology
*[`01_ownership.rs`](refreshers/01_ownership.rs) ·
[`03_memory_types.rs`](refreshers/03_memory_types.rs) · 60 min*

- **Build:** one directed graph of 1000 nodes implemented four ways — index links
  (`Vec<Node { edges: Vec<usize> }>`), shared handles (`Rc<RefCell<Node>>`), an arena
  (`Vec<Node>`) with borrowed adjacency (`&'a`), and a `Weak` parent pointer for the
  tree case — running the same BFS over each.
- **Break:** take two `&mut` nodes at once in the index version (E0499); walk the
  `Rc<RefCell>` version recursively into a double borrow; return a `&Node` from a function
  that owns the arena (E0515). Each design has its signature failure.
- **Explain:** the four designs' axes (ownership, aliasing, deletion, serialisation),
  which one you would choose for a cache versus a parser AST versus a UI tree, and why
  "just use `Rc<RefCell>`" is both a performance and a correctness decision.
- **Done when:** all four run the BFS with identical results and the four failure modes
  are listed beside them.

#### X02 · SPSC ring buffer with atomics
*[`07_concurrency.rs`](refreshers/07_concurrency.rs) ·
[`11_unsafe.rs`](refreshers/11_unsafe.rs) · 75 min*

- **Build:** a fixed-capacity SPSC ring over `UnsafeCell<[MaybeUninit<T>; N]>` with
  `AtomicUsize` head/tail, an `Acquire`/`Release` pair per slot handoff, and
  `unsafe impl Sync`; move 1M `u64`s through it; then the same test over a crossbeam
  channel as the reference implementation.
- **Break:** downgrade the orderings to `Relaxed` and explain why it may still pass on
  x86 (and what that hides), then run it under `cargo +nightly miri test` (nightly) or a
  `loom` model; make the index arithmetic wrap and show the empty/full ambiguity.
- **Explain:** exactly which two orderings are load-bearing, why x86 hides most ordering
  bugs, and what `loom` explores that a stress test does not.
- **Done when:** the stress test passes 100 runs and you can point at the two atomics
  that make the handoff sound.

#### X03 · Contention migration with measurements
*[`07_concurrency.rs`](refreshers/07_concurrency.rs) · 60 min*

- **Build:** one counter service in four generations — `Mutex<u64>`, `RwLock<u64>` on a
  90/10 read/write mix, `AtomicU64`, and sharded
  `Vec<CachePadded<AtomicU64>>`; 8 threads, 1M operations, ops/sec reported per
  generation.
- **Break:** strip the `#[repr(align(64))]` padding and watch false sharing return; put a
  `println!` inside the mutex's critical section and watch throughput collapse; drive
  `fetch_update` in a retry loop and show it can starve under contention.
- **Explain:** why `RwLock` loses on write-heavy mixes, what false sharing is at
  cache-line granularity, and when sharding is worth the read-side complexity.
- **Done when:** the four-generation table with ops/sec and a one-paragraph
  recommendation exist.

#### X04 · Deadlock and poisoning lab
*[`07_concurrency.rs`](refreshers/07_concurrency.rs) · 60 min*

- **Build:** two `Mutex<()>`s locked in opposite order by two threads, with a `Barrier`
  between the two locks so the deadlock is deterministic; a watchdog that reports which
  thread holds what by polling `try_lock` with a timeout; then the fixed, ordered version.
- **Break:** reproduce the deadlock; remove the predicate loop so a `Condvar` handoff
  loses a wake-up; panic while holding a lock and handle the resulting `PoisonError`
  (`into_inner()` versus propagating).
- **Explain:** which Coffman conditions your deadlock satisfies, why Rust's `Mutex` is not
  reentrant, and what poisoning actually protects (logical invariants, not memory safety).
- **Done when:** the deadlock reproduces on demand and the fixed build runs 100
  iterations clean.

#### X05 · Async traps lab
*[`08_async.rs`](refreshers/08_async.rs) ·
[`21_tokio_deep_dive.rs`](refreshers/21_tokio_deep_dive.rs) · 75 min*

- **Build:** a small tokio service with a bounded channel, a `select!` loop, a
  `spawn_blocking` step for CPU work, a `tokio::time::timeout` around a call that can
  hang, and a test that drops a future mid-flight.
- **Break:** (a) `std::fs::read` inside an async fn and measure a ticking task stalling;
  (b) a `MutexGuard` held across `.await` (E0277 at the await point); (c) an unbounded
  channel filling memory; (d) `select!` cancelling a non-cancellation-safe operation and
  losing data.
- **Explain:** why the runtime needs cooperative yields, what `spawn_blocking`'s pool
  shares with the async scheduler, and the "cancellation = drop + cleanup in `Drop`" model.
- **Done when:** all four traps are reproduced with a measurement or an error, and each
  has a written fix.

#### X06 · Miri deep dive (**nightly**)
*[`11_unsafe.rs`](refreshers/11_unsafe.rs) · 75 min*

No chapter mentions Miri — that is the point: it tests the claims the chapter makes.

- **Build:** a crate with three deliberate bugs — an out-of-bounds `read_volatile` on a
  slice pointer, two `&mut` derived from one `&mut T` via raw-pointer aliasing, and a
  `MaybeUninit` read before `write` — run `cargo +nightly miri test` and archive the
  three diagnostics verbatim; then fix all three to a clean run.
- **Break:** measure the slowdown (two or more orders of magnitude) and shrink the test to
  a minimal repro; disable `-Zmiri-strict-provenance` and note which bug it stops
  catching.
- **Explain:** what Miri models (the abstract machine, provenance, stacked/tree borrows)
  and what it cannot see (FFI, syscalls, real-thread interleavings unless you use seeds).
- **Done when:** three distinct UB reports are archived and the fixed version passes Miri.

#### X07 · FFI boundary
*[`11_unsafe.rs`](refreshers/11_unsafe.rs) ·
[`examples/ffi.rs`](refreshers/examples/ffi.rs) · 75 min*

- **Build:** a `cdylib` exporting `#[unsafe(no_mangle)] pub extern "C" fn` versions of
  the `examples/ffi.rs` add/greet/free trio, a hand-written C header, a `catch_unwind`
  guard so a panic cannot cross the boundary, and a `ctypes` or C caller that links it
  and runs the round trip.
- **Break:** let a panic escape into C and observe the abort; add the guard and show the
  process surviving with an error code; free a `CString` twice, and return a pointer to a
  local `String` and read the dangling value.
- **Explain:** what `extern "C"` fixes (calling convention, no name mangling), why
  `#[no_mangle]` requires `unsafe` in edition 2024, and the ownership contract every
  `*mut c_char` return value creates.
- **Done when:** the foreign caller runs the round trip and the panic-safety guard is
  demonstrated.

#### X08 · Tokio internals
*[`21_tokio_deep_dive.rs`](refreshers/21_tokio_deep_dive.rs) · 75 min*

- **Build:** the same four CPU-heavy tasks on `#[tokio::main]` (multi-thread) and on
  `Builder::new_current_thread().enable_all()`, timed; 32 blocking jobs submitted to
  `spawn_blocking` on a 2-worker runtime; a task-local versus a thread-local read from
  the same task (neither is in the chapter); a `JoinHandle::abort` observed through a
  `Drop` guard.
- **Break:** starve the current-thread runtime with a synchronous loop and show timers
  firing late; call `block_on` from inside a task (panic); abort a task holding a
  `Mutex` guard and inspect the `Drop`/poison aftermath.
- **Explain:** work-stealing versus current-thread scheduling, why `spawn_blocking` is
  not for long CPU work, and how the timer's millisecond granularity bounds your latency.
- **Done when:** a two-runtime timing table plus the abort/`Drop` observation are
  recorded.

#### X09 · Error strategy refactor
*[`06_error_handling.rs`](refreshers/06_error_handling.rs) ·
[`15_error_handling_strategies.rs`](refreshers/15_error_handling_strategies.rs) · 60 min*

- **Build:** take a small binary returning `Box<dyn Error>` everywhere and refactor it to
  a `thiserror` domain enum in the library plus `anyhow::Context` at `main`; write the
  error → HTTP status table; mark the enum `#[non_exhaustive]` and test the `Display`
  strings.
- **Break:** keep `Box<dyn Error>` in a library API and show a caller cannot `match` on
  it; add a variant without `#[non_exhaustive]` and show a downstream exhaustive `match`
  break; `.unwrap()` inside a request path and read the 500 with no context in the log.
- **Explain:** the library/binary split (`thiserror` vs `anyhow`), why `source()` matters
  more than the message, and which errors deserve a retry (`is_retryable` on the enum).
- **Done when:** the refactor diff and the status table are both in your notes.

#### X10 · Cross-platform split
*[`19_deployment_production.rs`](refreshers/19_deployment_production.rs) ·
[`11_unsafe.rs`](refreshers/11_unsafe.rs) · 75 min*

- **Build:** a `PlatformFile` abstraction with a `#[cfg(unix)]` module (`FileExt`) and a
  `#[cfg(windows)]` module (`HANDLE` via `windows-sys`, as the `049 --- safe_wrapper_over_ffi` crate does),
  a `#[cfg]`-free business layer, `Path`/`OsStr` throughout, and a
  `cargo check --target x86_64-pc-windows-gnu` run (install the target once).
- **Break:** call `std::os::unix` from the Windows module — the error appears only for a
  Windows build; hard-code `\` in a path; use `to_string_lossy` and show a non-UTF-8
  filename silently mangled.
- **Explain:** why `cfg` is not `#ifdef` over an include path (all modules are still
  parsed), why `OsStr` exists, and what a CI matrix would have to cover.
- **Done when:** the business layer contains zero `cfg` attributes and both platform
  modules at least type-check.

### P — Peripheral blocks (90+ minutes)

#### P01 · Mini async executor
*[`08_async.rs`](refreshers/08_async.rs) ·
[`21_tokio_deep_dive.rs`](refreshers/21_tokio_deep_dive.rs) · 90+ min*

- **Build:** hand-written `Future` impls for `YieldNow` and a `Timer`, a `Waker` built from
  `RawWaker`/`Arc<WakerState>`, and an executor polling a `VecDeque` of tasks that parks
  on a `Condvar` when empty; `block_on` it.
- **Break:** drop a `Waker` without waking so the task never completes (prove it with a
  timeout); poll after `Poll::Ready`; move a self-referential future after pinning and let
  Miri catch it.
- **Explain:** what `Pin` guarantees, why `RawWaker` needs manual `clone`/`wake`/`drop`,
  and how Tokio's scheduler differs from your 60-line one.
- **Done when:** two concurrent timers run to completion and the hang experiment is
  demonstrated.

#### P02 · Proc-macro crate
*[`12_macros.rs`](refreshers/12_macros.rs) · 90+ min*

- **Build:** one `proc-macro` crate containing a derive (`#[derive(Describe)]`, reused from
  D08), an attribute macro (`#[timed]` wrapping the function body in `Instant::now()` plus a
  `tracing` event), and a function-like macro (`sql_like!` checking parameter count at
  expansion time); test the compile-fail behaviour with `trybuild`.
- **Break:** expand into code that does not compile and note where the error points
  (into the macro, not the caller) — fix with `quote_spanned!`; shadow `Result` inside the
  expansion and watch the caller's code break (proc-macro hygiene is *not* automatic).
- **Explain:** the `proc_macro` types (`TokenStream`, `Span`, `Ident`), why spans decide
  error quality, and why `trybuild` is the only honest way to test compile-fail output.
- **Done when:** all three macros work and one `trybuild` compile-fail test is green.

#### P03 · quickcheck and fuzzing
*[`14_advanced_testing.rs`](refreshers/14_advanced_testing.rs) · 90+ min*

- **Build:** `quickcheck` properties for S03's parser (the sum of fields equals the loop
  result; encode/decode round-trips for a TLV frame) with `Arbitrary` generators covering
  empty, Unicode, and boundary-length input; then a `cargo-fuzz` target (nightly) or a
  seeded random harness with manual shrinking over the same decoder.
- **Break:** plant an off-by-one in the length check and let quickcheck find it; read the
  shrunk counterexample and explain why shrinking is the real value; fuzz until a panic
  appears and minimise the input by hand.
- **Explain:** property versus example tests, what a corpus buys across runs, and how to
  phrase an invariant so that a generator can falsify it.
- **Done when:** one property fails, shrinks to a minimal input, is fixed, and the input is
  kept as a regression test.

#### P04 · Windows and `unsafe` deep dive — **P3, optional**
*[`03_memory_types.rs`](refreshers/03_memory_types.rs) ·
[`11_unsafe.rs`](refreshers/11_unsafe.rs) · 90+ min*

- **Build:** a `VirtualBuffer` over `VirtualAlloc`/`VirtualFree` with a `# Safety` section,
  a justified `unsafe impl Send`, and a `Drop` that asserts the pointer is non-null;
  cross-check with `cargo check --target x86_64-pc-windows-gnu`.
- **Break:** free twice; drop the wrapper then use the slice (show that Miri cannot see
  FFI, but `-Zsanitizer=address` on nightly can); `mem::forget` the buffer and show the OS
  reclaiming at exit, which is why leaks are survivable but still wrong.
- **Explain:** why the allocation can be `Send` but not `Sync`, and why this whole drill is
  P3 unless the target role is Windows systems work.
- **Done when:** the wrapper type-checks for Windows and the safety argument is written
  down.

#### P05 · Axum versus Actix bake-off
*[`13_web_frameworks.rs`](refreshers/13_web_frameworks.rs) ·
[`examples/axum.rs`](refreshers/examples/axum.rs) ·
[`examples/actix-web.rs`](refreshers/examples/actix-web.rs) · 90+ min*

- **Build:** the same `GET /users/:id` plus `POST /users` plus error mapping in both
  frameworks (`054 --- simple_router/axum` and `054 --- simple_router/actix` are the starting shapes — the
  actix starter is only a `web::Path` GET and a bodyless POST, so the JSON extractor is
  yours to add), a shared `trait UserStore` injected into both, and the same two tests per
  framework.
- **Break:** port a handler 1:1 and hit the extractor/ownership differences
  (`Data<Arc<_>>` vs `State`, `web::Json` vs `Json`, `Result<_, Error>` vs
  `IntoResponse`); load-test both (`oha` or `wrk`) and state whether the difference is
  meaningful.
- **Explain:** which framework you would pick for a new service and why, how each
  middleware model differs, and what the benchmark does *not* tell you.
- **Done when:** both implementations pass the same tests and the comparison fits one page.

### Six-week schedule

Runs alongside [the plan](#6-the-30-day-plan); the "Plan days" column points at the §6 day numbers so nothing has to be renumbered.

| Week | Theme | Drills | ≈ Time | Plan days |
|------|-------|--------|--------|-----------|
| 1 | Language reactivation | W01–W14 (two per day) | 3.5 h | 1–7 |
| 2 | Ownership, traits, errors | S01, S02, S03, S05, S07, D01, D05 | 4–4.5 h | 8–14 |
| 3 | Concurrency and async | S04, S08, S09, S10, D02, D03, X04 | 4.5–5 h | 15–21 |
| 4 | Backend, tooling, measurement | D09, D10, D11, D12, D13, S11 | ≈5 h | 22–28 |
| 5 | Systems, unsafe, deployment | X01, X02, X03, X05, X06, D06, D14 | ≈7.5 h | 29–30 + overflow |
| 6 | Spaced re-derivation | S06, S12, D07, X09 + 3 weakest re-run unaided | ≈4.5 h | after day 30 |

Cadence: **seven sessions per week** — one drill on each weekday, two at the weekend — and
the block length does the adjusting: 15 minutes in week 1, 45–60 in weeks 2–4, 60–90 in
week 5. If a week slips, drop from the bottom of that week's list; never drop the week-6
re-derivation, that is where fixation actually happens.

#### 20-hour route (P0/P1 only)

When there is no time for the full catalogue, this subset carries the highest signal in
17.5–20 hours — 17.5 if every deep block stops at its stated minimum, 20 if they run long:

1. **Warm-ups, 2 h:** W01, W02, W03, W04, W05, W08, W09, W10.
2. **Standards, 3 h:** S01, S02, S04, S10, S11, S12.
3. **Deep, 8–11 h:** D01, D02, D03, D04, D05, D06, D09, D10, D11, D12, D14.
4. **Systems, 4–4.5 h:** X01, X04, X05, X09.

The P block is excluded on this route; it is P2/P3 by design.

### Re-verification rules

Every drill is re-run, not re-read. Use the same commands everywhere so results stay
comparable.

```sh
# inside any exercise crate: lints, formatting, tests
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo test

# a single-file drill with no crate
rustc --edition 2024 -D warnings -g drill.rs -o /tmp/drill && /tmp/drill

# undefined behaviour inside unsafe code (needs a nightly toolchain)
rustup toolchain install nightly --component miri
cargo +nightly miri test

# dependency hygiene
cargo audit && cargo outdated

# "did that abstraction cost anything?" — save a baseline before changing code
cargo bench -- --save-baseline before
```

Log one line per drill — this is the only artefact that proves fixation:

```
2026-03-04  D06  SparseVec        surprise: drop_in_place + slice drop = double free (Miri caught it)
2026-03-06  D06  re-run D+2       from scratch, no notes: passed once the invariant list was written first
2026-03-11  D06  re-run D+7       passed; kept the three Miri reports in NOTES.md
```

Rules:

- **D+2 and D+7 re-runs are unaided.** No `refreshers`, no previous solution. If it does
  not compile from memory, that *is* the finding.
- A drill counts as done only when the "Break" step produced a diagnostic you can explain
  — an error code, a Miri report, a deadlock, a benchmark that lied. A green build alone
  means you typed, not learned.
- Keep the diagnostics (rustc errors, Miri reports, sanitizer output, `cargo tree` diffs)
  in the file as comments; they are the highest-value part of the notes.
- Re-run the week-6 set once a quarter; anything rusty goes back into rotation.

## 6. The 30-day plan

Source: *Senior Engineer Interview Preparation* (Topics 3, 4, and 7), §3.

**Target:** Senior software engineering roles across systems, backend, and general
software engineering. **Market:** Remote international companies.

> Adjust the sequence based on your mock-interview results. Each *Deliverable* is
> evidence of readiness — not merely time spent studying.

> **Daily 30-minute theory block.** Alongside this plan, run one drill from
> [the drills](#5-theory-drills) each day — Week 1 pairs two 15-minute warm-ups
> instead. Each week's drill cluster is named under its heading; the block is additive to
> the day's coding work, never a replacement for it.

### Week 1 — Reactivate your technical skills

> **Theory drills this week:** W01–W14 — two 15-minute warm-ups per day (3.5 h).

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

> **Theory drills this week:** S01, S02, S03, S05, S07, D01, D05 (4–4.5 h).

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

> **Theory drills this week:** S04, S08, S09, S10, D02, D03, X04 (4.5–5 h).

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

> **Theory drills this week:** D09, D10, D11, D12, D13, S11 (≈5 h).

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

The 30 days above are the sprint. The theory drills run two more weeks, then drop to a
maintenance cadence. The rule stays the same: one block per day, ending in a failure you
can explain.

#### Week 5 — Systems block
- X01 borrow-checker archaeology, X02 SPSC ring buffer, X03 contention migration,
  X05 async traps, X06 Miri deep dive, D06 sound `unsafe` wrapper, D14 deployment artefact.
- ≈7.5 h. Run X06 only if a nightly toolchain is available; otherwise use the documented
  stable substitute and record what you could not observe.

#### Week 6 — Spaced re-derivation
- S06 plugin registry, S12 typestate, D07 `macro_rules!`, X09 error strategy refactor.
- Plus the **three weakest drills re-run unaided** — chosen from the log file, not from
  preference.
- ≈4.5 h for the four drills plus the three unaided re-runs. Do not skip this week;
  spacing is where fixation happens.

#### Ongoing (monthly, ≈1 h)
- Re-run any drill whose last log entry is older than a quarter.
- Keep the log: it is the only evidence that the theory is retrievable, and it is ready-made
  material for "what have you learned recently?".

**Deliverable:** a drill log with at least three unaided re-runs, no entry older than a
quarter, and the re-verification commands in §5 run against the crate you touched
that month.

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

Check these only after the matching drill in [the drills](#5-theory-drills) has
been re-run **unaided at D+7** — recall, not recognition.

- [ ] Name the rule behind any borrow-checker error and fix it with the smallest change
  (W03–W05).
- [ ] Expand elided lifetimes by hand and explain all three elision rules (W05).
- [ ] Choose static vs dynamic dispatch with a reason, and say what breaks object
  safety (W08, S06).
- [ ] Choose `thiserror` vs `anyhow` vs `Box<dyn Error>` per layer and carry a source
  chain (S02, X09).
- [ ] Reason about `Send`/`Sync` and name the two orderings that make a handoff sound
  (S10, X02).
- [ ] Explain async cancellation as drop, and spot a non-cancellation-safe operation
  (S09, X05).
- [ ] Write a `# Safety` contract and state what Miri can and cannot see (D06, X06).
- [ ] Justify a toolchain: clippy, fmt, audit, miri, bench — what each one catches
  (W14, D13).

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

Larger reference projects live in [`projects/`](projects) (`jwt-auth`, `axum-webserver`,
`taskflow`, `kafka-event-processor`, `rust-payment-engine`) and the chapter text the drills
point back at lives in [`refreshers/`](refreshers). They are *not* numbered — the ladder is
for interview-sized artefacts you build from scratch, and numbering reading material would
blur "an artefact I can defend" into "something I read".

The same rule covers an item's `reference/` subdirectory: it is context the item is built
around, never compiled, and never part of the artefact contract, the test total or the audit
numbers.

## 9. Conventions

- **The number is the position in the curriculum, not a chapter id.** It never changes; a
  withdrawn item keeps its slot and a new one takes the next free number.
- **Directory names contain spaces** — `001 --- fizzbuzz` — so they read as ladder rows in
  any listing. `cargo` handles them, and markdown links use `<...>` targets.
- **Comments carry the *why*:** `//!` states the purpose and the complexity, `///` documents
  the public API, `// why:` marks each non-obvious decision, and `// SAFETY:` is mandatory
  on every `unsafe` block.
- **Claims that can be measured must be measured.** An item that says "`reserve` avoids
  reallocation" ships a test that counts copies, and its README quotes what the test asserts.
- **Drill ids are stable.** `W01`…`P05` are referenced from item READMEs, from the catalogue
  and from the INDEX; changing one means updating all three, which `verify.py` checks.
