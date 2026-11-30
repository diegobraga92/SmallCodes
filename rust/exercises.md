## How to practise

For each 30–60 minute session:

1. Spend 5 minutes designing the API on paper first.
2. Write clean, idiomatic Rust; let the borrow checker guide the design.
3. Add 2–3 unit tests.
4. Explain the tradeoffs aloud: ownership/borrowing, trait vs enum, sync vs async, error
   modeling, complexity.
5. Explain how you would productionise it.

That mimics senior interviews far better than pure algorithm grinding.

**Theory first.** Open each session with 5 minutes of unaided recall: state the rule
(ownership, elision, error taxonomy, cancellation) before touching the keyboard.
[`theory_drills.md`](theory_drills.md) provides 55 time-boxed drills that target exactly
those gaps, one per `refreshers` chapter.

**Work in number order.** [`000 --- INDEX.md`](<practices/000 --- INDEX.md>) is the ordered ladder —
`001` FizzBuzz through `062` TCP mailbox — and the only place where numbers, state and
provenance live. The tables below keep the same numbers but group items by theme, so a
theme can be practised in isolation without losing its place in the ladder.

## Priority legend

| Priority | Meaning |
|----------|---------|
| **P0** | Practice first — highest signal for senior loops. |
| **P1** | Important next. |
| **P2** | Specialized / advanced. |
| **P3** | Defer unless the target role demands it. |

Times are approximate interview-sized sessions (45–60 min box, including basic testing).
Advanced topics (mini async executor, lock-free queues) deserve separate learning
sessions rather than a forced interview-length limit.

`Code` links a finished item; a dash means the number is still `planned` (reserved, empty).

---

## A. Core system exercises

| # | P | Exercise | Scope / senior signal | Time | Code |
|---|----|----------|----------------------|------|------|
| 030 | P0 | Bounded blocking queue | Blocking push/pop, close, blocked waiters; `Mutex` + `Condvar`, deadlock awareness, backpressure. | 45–60 min | [`030`](<practices/030 --- bounded_blocking_queue>) |
| 031 | P0 | Thread pool | `execute` an `FnOnce() + Send + 'static`; worker lifecycle, `mpsc`, graceful shutdown/`Drop`. | 45–60 min | [`031`](<practices/031 --- thread_pool>) |
| 019 | P0 | LRU cache | O(1) average get/put and capacity eviction; `HashMap` + ordering, complexity. | 30–45 min | [`019`](<practices/019 --- lru_cache>) |
| 039 | P0 | TLV binary protocol | Encode/decode type-length-value messages; bounds, endianness, malformed input. | 40–60 min | — |
| 040 | P0 | Backup manifest diff | Compare two manifests and report added/deleted/modified; start without filesystem scanning. | 40–60 min | — |
| 043 | P1 | Token bucket rate limiter | `try_acquire`, time-based refill, injectable clock, then synchronisation; `Instant` vs `SystemTime`, deterministic testing. | 30–45 min | [`043`](<practices/043 --- token_bucket_rate_limiter>) |
| 044 | P1 | Circuit breaker | Closed/open/half-open states, failure thresholds, reset timeout. | 40–60 min | — |
| 041 | P1 | Length-prefixed TCP framing | Partial reads/writes, malformed frames before a full server. | 45–60 min | — |
| 042 | P1 | Retry with backoff and jitter | Bound attempts, classify retryable errors, inject delays, add cancellation; `FnMut` vs `FnOnce`. | 30–45 min | — |
| 021 | P1 | TTL key-value store | get/set/delete + expiry with a deterministic clock; add snapshots later. | 40–60 min | [`021`](<practices/021 --- ttl_kv_store>) |
| 020 | P1 | Ring buffer | Fixed capacity, wraparound/overwrite semantics; blocking mode as an extension. | 30–45 min | — |
| 026 | P1 | Merge k sorted streams | `BinaryHeap`, custom ordering, empty streams, complexity. | 30–45 min | — |
| 032 | P1 | Producer–consumer system | One producer, many consumers; channels, data-race avoidance, graceful shutdown. | 40–60 min | — |
| 029 | P1 | Thread-safe counter | `Arc` + `AtomicUsize` vs `Mutex`; contention discussion. | 20–30 min | [`029`](<practices/029 --- threadsafe_counter>) |
| 033 | P1 | Simple logger | Log-level enum, thread-safe, stdout; enum design + trait impls. | 30–45 min | [`033`](<practices/033 --- simple_logger>) |
| 038 | P2 | Consistent hashing ring | Virtual nodes, deterministic placement, node add/remove. | 40–60 min | — |
| 035 | P2 | Timer heap / scheduler | Min-heap schedule/cancel/expire; time handling, priority-queue usage. | 45–60 min | — |
| 034 | P2 | Event bus / observer | subscribe/unsubscribe/publish; trait bounds, `Arc`, thread safety. | 40–60 min | — |
| 048 | P2 | Lock-free SPSC queue | Atomics, memory ordering, `Send`/`Sync`; attempt after the blocking queue. | 60+ min | — |
| 037 | P2 | Metrics collector | Counters/gauges/histogram; data modeling, concurrency, API design. | 30–45 min | — |
| 022 | P2 | Generic cache with expiration | Keyed `K, V` with TTL; trait bounds; background cleanup thread. | 40–60 min | — |
| 036 | P2 | Debouncer | Rapid events → process the last after a delay; threading, timing, channel coordination. | 30–45 min | — |
| 028 | P2 | Deduplicator with bounded memory | Stream dedupe within a memory bound; hashing tradeoffs, Bloom-filter discussion. | 30–45 min | — |
| 049 | P2 | Safe wrapper around unsafe API | Encapsulate raw-pointer usage; soundness boundary, docs, justify `unsafe`. | 30–45 min | [`049`](<practices/049 --- safe_wrapper_over_ffi>) |
| 014 | P2 | Interior-mutability cache | `LazyCache<T>::get_or_init`; `RefCell` vs `Mutex` vs `OnceCell`. | 30–45 min | — |
| 011 | P2 | Borrowing text index (lifetimes) | `WordIndex<'a>`; explicit lifetimes, `&str` slicing, zero-copy design. | 40–60 min | [`011`](<practices/011 --- text_index_lifetimes>) |

## B. Rust language, async & backend drills

| # | P | Exercise | Scope / senior signal | Time | Code |
|---|----|----------|----------------------|------|------|
| 056 | P0 | JWT authentication with Axum | Login, token validation, protected endpoint via a JWT crate; request extensions, secret handling, expiration/clock skew. | 45–60 min | [`056`](<practices/056 --- jwt_auth>) |
| 055 | P0 | CRUD endpoint with Axum | Routing, request validation, shared state (`Arc`), status codes, tests. | 40–60 min | [`054`](<practices/054 --- simple_router>) (seed) |
| 057 | P0 | PostgreSQL-backed endpoint | SQLx (or the target-job framework); parameterised queries, error mapping. | 45–60 min | [`057`](<practices/057 --- sql_backend_endpoint>) |
| 054 | P0 | Simple router | Match request path to handler (`GET /users/:id`); pattern matching, routing vs handling separation. | 30–45 min | [`054`](<practices/054 --- simple_router>) |
| 010 | P1 | Custom error type and conversions | `Result`, `?`, domain errors, `TryFrom`, mapping errors to HTTP responses. | 30–45 min | [`010`](<practices/010 --- newtype_and_tryfrom>) |
| 059 | P1 | Typestate / enum state machine | Model valid transitions (e.g. a backup-job lifecycle). | 30–45 min | — |
| 045 | P1 | Parallel file scanner | `rayon`, error aggregation, performance with a small initial scope. | 40–60 min | — |
| 060 | P1 | Trait-object plugin system | `dyn Trait`, object safety, ownership, error types. | 40–60 min | — |
| 050 | P1 | Async worker pool | Bounded work, shutdown/cancellation, error propagation. | 45–60 min | [`050`](<practices/050 --- async_worker_pool>) |
| 051 | P1 | Async job runner (Tokio) | Bounded concurrency via `Semaphore`; `Send` across await points. | 45–60 min | — |
| 052 | P1 | Graceful shutdown worker system | Channel-closing semantics, `JoinHandle`, `Drop`, cancellation. | 45–60 min | — |
| 058 | P1 | Repository trait with dependency injection | `Arc<dyn UserRepository + Send + Sync>`, mock impl; inversion of control. | 40–60 min | — |
| 047 | P1 | HTTP client abstraction | `trait HttpClient` + mock; dependency inversion, testability. | 30–45 min | — |
| 046 | P1 | Versioned API payload handling | `enum CreateUserRequest { V1, V2 }` → unified domain; enum modeling, backward compatibility. | 40–60 min | — |
| 018 | P1 | Expression evaluator | Evaluate `"3 + 4 * 2"`; tokenization vs evaluation, stack modeling, errors. | 45–60 min | — |
| 013 | P2 | Iterator adapter with lifetimes | Implement one adapter (`window`/`dedup`), not a whole iterator library. | 30–45 min | [`012`](<practices/012 --- custom_iterator>) (seed) |
| 012 | P2 | Custom iterator implementation | Implement `Iterator` (e.g. `EvenNumbers`); state ownership, lifetimes if borrowing. | 30–45 min | [`012`](<practices/012 --- custom_iterator>) |
| 009 | P2 | Zero-copy CSV line parser | `parse_line(&str) -> Result<Vec<&str>, ParseError>`; slicing, lifetimes, malformed input. | 30–45 min | [`009`](<practices/009 --- zero_copy_csv_parser>) |
| 015 | P2 | Shared-state primitives | Choosing `Rc`/`RefCell` vs `Arc`/`Mutex`; reimplementing std types unnecessary. | 30–45 min | — |
| 061 | P2 | Small domain-driven module | `Order`/`OrderItem`/status transitions; valid transitions, module boundaries. | 40–60 min | — |
| 017 | P2 | Miri / clippy debugging | Diagnose a concrete issue rather than only clearing warnings. | 30–45 min | — |
| 053 | P3 | Mini async executor | Runtime internals; defer unless targeting runtime/infrastructure work. | 60+ min | — |
| 016 | P2 | Config loader with precedence | `--config`, `--port`, counted `-v`; flag > env > file, with a test per layer. | 30–45 min | [`016`](<practices/016 --- config_loader>) |
| 062 | P2 | TCP mailbox server | Concurrent clients, a shared queue behind a `Mutex`, per-connection threads, graceful shutdown on disconnect; where a real server would split read/write halves. | 45–60 min | [`062`](<practices/062 --- tcp_mailbox_server>) |

> The six theory-fixation rows at the end of the old table B were not artefacts; they now
> live only in [`theory_drills.md`](theory_drills.md) (W03–W05, W08, S02, S06, S09, X05,
> X06, X09, S11, D13). Each INDEX row lists the drills that match its item.
>
> The old catalogue also carried a P3 "unsafe SPSC queue" beside the P2 "lock-free SPSC
> queue" — same artefact at two levels, so both are 048: implement it with atomics first,
> then rewrite the ring with raw pointers and `unsafe impl Send`.

## C. Algorithms & data structures

| # | P | Exercise | Scope / senior signal | Time | Code |
|---|----|----------|-----------------------|------|------|
| 023 | P1 | Streaming median | Two heaps; complexity analysis; ownership modeling. | 30–45 min | [`023`](<practices/023 --- streaming_median>) |
| 024 | P1 | Generic binary search tree | insert/contains/inorder iterator; `Option<Box<Node<T>>>`, generics with `Ord`. | 45–60 min | [`024`](<practices/024 --- binary_search_tree>) |
| 027 | P2 | Graph with BFS and DFS | Adjacency list; borrowing with graph structures, visited tracking. | 30–45 min | — |
| 025 | P2 | Top-K frequent elements | `BinaryHeap`, complexity. | 30–45 min | — |
| 001 | P2 | Warm-up: FizzBuzz | Divisibility, `match` on tuples, no allocation in the hot path. | 15–30 min | [`001`](<practices/001 --- fizzbuzz>) |
| 002 | P2 | Warm-up: reverse a string | `chars` vs bytes, UTF-8, `Cow`, in-place swap on `Vec<u8>`. | 15–30 min | [`002`](<practices/002 --- reverse_string>) |
| 003 | P2 | Warm-up: count vowels | Iterators, `matches!`, byte vs char semantics. | 15–30 min | [`003`](<practices/003 --- vowel_counter>) |
| 004 | P2 | Warm-up: max of a slice | No indexing, `Option` return, empty-slice contract. | 15–30 min | [`004`](<practices/004 --- max_value>) |
| 005 | P2 | Warm-up: palindrome | Two pointers, `chars().rev()`, Unicode caveats. | 15–30 min | [`005`](<practices/005 --- palindrome_check>) |
| 006 | P2 | Warm-up: prime check | `sqrt` bound, overflow at `i * i`, early exit. | 15–30 min | [`006`](<practices/006 --- prime_check>) |
| 007 | P2 | Warm-up: fibonacci | Iteration vs memoisation, `u64` overflow, recursion depth. | 15–30 min | [`007`](<practices/007 --- fibonacci>) |
| 008 | P2 | Warm-up: two-sum indices | `HashMap` vs sort+two-pointer, duplicate keys, one-pass. | 15–30 min | [`008`](<practices/008 --- two_sum>) |

## D. Suggested first pass (Rust)

> **JWT authentication with Axum → CRUD API with Axum → PostgreSQL endpoint →
> streaming/zero-copy parser → bounded async worker → typestate / backup-job state
> machine.**

Ordered starting point (six Rust exercises). Time-box each to **45–60 minutes**; keep
advanced topics (mini async executor, lock-free queues) for separate learning sessions.

That is, in ladder numbers: **056 → 055 → 057 → 009 → 050 → 059**. It skips T0–T2, so
pair it with `python3 catalog/verify.py --strict` and the warm-ups you actually fail.

## E. Follow-ups by target role

| Target role | Recommended follow-ups |
|-------------|------------------------|
| Rust backend | Idempotent endpoint, pagination, middleware, database transactions, resilient HTTP client. |
| Systems / infrastructure | TCP framing, circuit breaker, rate limiter, TTL store, custom allocators. |
| Distributed systems | Consistent hashing, event processing, retries, timer scheduling. |

> **Rust backend gap to cover explicitly:** idempotency, pagination, middleware, database
> transactions, and resilient downstream HTTP clients.

## F. Theory-fixation block

The exercises above build artefacts. These drills fixate the *rules* behind them:
15–90 minute blocks mapped one-to-one onto the [`refreshers`](refreshers) chapters,
each ending in a deliberate failure you must explain. Full descriptions, the fixation
ladder, the six-week schedule and the reverse index live in
[`theory_drills.md`](theory_drills.md).

| Block | Drills | Chapters | Why it earns its time |
|-------|--------|----------|-----------------------|
| Warm-ups | W01–W14 (15 min) | 00–11 | Semantics you must recall without an editor: overflow, UTF-8, moves, NLL, elision, `Fn` traits, modules, features. |
| Standards | S01–S12 (30 min) | 00–16, 21 | One utility per chapter: newtype, `thiserror`, zero-copy parser, `Condvar` queue, plugin registry, typestate. |
| Deep | D01–D14 (45–60 min) | 02–21 | Two chapters per artefact: unsafe-free LRU, thread pool, `JoinSet`, graceful shutdown, `MaybeUninit`, `macro_rules!`, SQLx, tracing, Docker. |
| Systems | X01–X10 (60–90 min) | 01–21 | Only learnable by running: four ownership designs, SPSC atomics, contention, deadlock, async traps, Miri, FFI, cross-platform. |
| Peripheral | P01–P05 (90+ min) | 03–21 | Executor internals, proc macros, fuzzing, Windows `unsafe`, axum vs actix — P2/P3. |

Start with the drills that match the exercise you just failed: an E0502 during the LRU
means W04, an `IntoResponse` detour in the CRUD endpoint means D09. Each drill's
**Break** step is the interview question you did not want to be asked.
