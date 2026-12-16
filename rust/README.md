# Rust interview track

35 single-sitting practice items plus longer projects, refreshers and labs.
The practices are ordered by difficulty and each fits one interview-style
sitting. The root of an item is the starter and prompt; `solution/` is the
reference implementation with its tests.

## How to work

1. Start at `001` and move down. Open the README, read the problem and
   constraints, and implement in the starter crate at the item root.
2. Run `cargo test --offline` and add your own checks as needed. Only then open
   `solution/` and compare with `cd solution && cargo test --offline`.
3. Keep a session to the stated time. If it overruns, stop and note the
   missing invariant rather than pushing through.
4. Items that need multi-file structure or external services live in
   `projects/`; reference notes live in `refreshers/`; platform material lives
   in `labs/`.

## Practices

| # | Exercise | Time | Topics |
|---|----------|------|--------|
| 001 | [Fixed-capacity ring buffer](<practices/001 --- ring_buffer>) | 30 min | data-structures, ring-buffer |
| 002 | [LRU cache](<practices/002 --- lru_cache>) | 40 min | data-structures, lru, caching |
| 003 | [Expiring cache with a deterministic clock](<practices/003 --- ttl_cache>) | 35 min | caching, ttl, generics |
| 004 | [Streaming median with two heaps](<practices/004 --- streaming_median>) | 35 min | heaps, streaming |
| 005 | [Generic binary search tree and iterator](<practices/005 --- binary_search_tree>) | 45 min | trees, iterators, generics |
| 006 | [Top-K frequent values with a min-heap](<practices/006 --- top_k_frequent>) | 35 min | heaps, selection |
| 007 | [k-way merge of sorted streams](<practices/007 --- merge_k_sorted>) | 35 min | heaps, merging |
| 008 | [Graph traversal: BFS and DFS](<practices/008 --- graph_traversal>) | 40 min | graphs, bfs, dfs |
| 009 | [Bounded-memory streaming deduplication](<practices/009 --- streaming_deduplicator>) | 40 min | hashing, bloom-filter, streaming |
| 010 | [Recursive-descent expression evaluator](<practices/010 --- expression_evaluator>) | 45 min | parsing, recursion |
| 011 | [Atomic counter shared across threads](<practices/011 --- atomic_counter>) | 30 min | threads, atomics |
| 012 | [Bounded blocking queue](<practices/012 --- blocking_queue>) | 45 min | threads, condvar, mutex |
| 013 | [Thread pool with graceful shutdown](<practices/013 --- thread_pool>) | 45 min | threads, channels, raii |
| 014 | [Event bus / observer pattern](<practices/014 --- event_bus>) | 35 min | observer, closures |
| 015 | [Min-heap timer scheduler](<practices/015 --- timer_scheduler>) | 40 min | scheduling, heaps |
| 016 | [Consistent hashing ring](<practices/016 --- consistent_hashing_ring>) | 45 min | hashing, distributed |
| 017 | [TLV binary protocol](<practices/017 --- tlv_protocol>) | 40 min | binary, protocol, encoding |
| 018 | [Backup manifest diff](<practices/018 --- manifest_diff>) | 35 min | diff, hashing |
| 019 | [Length-prefixed TCP framing](<practices/019 --- tcp_framing_server>) | 45 min | framing, protocol, tcp |
| 020 | [Token-bucket rate limiter](<practices/020 --- rate_limiter>) | 35 min | time-based accounting, floats, deterministic tests |
| 021 | [Retry with exponential backoff](<practices/021 --- retry_backoff>) | 35 min | generics, closures, error handling, policy design |
| 022 | [Circuit breaker](<practices/022 --- circuit_breaker>) | 40 min | state machines, resilience patterns, deterministic time |
| 023 | [Data parallelism with scoped threads](<practices/023 --- parallel_map>) | 45 min | threads, parallelism |
| 024 | [An HTTP client trait and its mock](<practices/024 --- http_client_trait>) | 35 min | traits, testing, http |
| 025 | [Async bounded workers and shutdown](<practices/025 --- async_bounded_workers>) | 45 min | tokio, semaphore, select, channels, cancellation |
| 026 | [CSV parser](<practices/026 --- csv_parser>) | 40 min | parsing, state machines, iterators, error types |
| 027 | [JWT issuing and verification](<practices/027 --- jwt_auth>) | 40 min | JWT, HS256, serde, expiry, authentication |
| 028 | [JSON CRUD HTTP endpoint](<practices/028 --- http_json_endpoint>) | 60 min | axum, serde, state, status codes, tower tests |
| 029 | [SQLite note repository](<practices/029 --- sqlite_repository>) | 60 min | sqlx, sqlite, transactions, unique constraints, pagination |
| 030 | [Typed API errors](<practices/030 --- typed_api_errors>) | 45 min | error enums, conversion, validation, axum responses |
| 031 | [Auth middleware and extractor](<practices/031 --- auth_middleware>) | 60 min | axum middleware, extractors, JWT, argon2, RBAC |
| 032 | [Async timeout and cancellation](<practices/032 --- async_cancellation>) | 45 min | tokio timeout, select, watch, cancellation |
| 033 | [Cursor pagination](<practices/033 --- cursor_pagination>) | 45 min | pagination, keyset cursors, ordering, validation |
| 034 | [Idempotency store](<practices/034 --- idempotency_store>) | 45 min | idempotency keys, ttl, fingerprints, retries |
| 035 | [URL shortener service](<practices/035 --- url_shortener>) | 60 min | axum, state, base62, redirects, api errors |

## Projects, refreshers and labs

- [projects/](projects/README.md) — async services, lock-free queues, macros,
  observability and other multi-file artefacts.
- `refreshers/` — ownership, traits, stdlib, async, web and tooling notes.
- `labs/` — platform-specific material not part of the ladder.

## Checking

No global verifier: each practice is standalone.

```sh
cd "rust/practices/001 --- ring_buffer"
cargo test --offline
cd solution && cargo test --offline
```
