# 057 — SQL-backed notes endpoint (Axum + JWT + SQLite)

## Problem

One small HTTP service, wiring the pieces a backend interview actually probes:

1. `POST /login` — check credentials against SQLite, mint an HS256 JWT.
2. Protected routes — verify the JWT, apply a per-user sliding-window rate limit, then run
   the handler. `POST /notes` writes a row whose author is the *signed* user id.
3. `GET /notes` — public read, so you can see the data without a token.
4. SQLite has to stay healthy: WAL mode, idempotent schema, graceful shutdown, and a
   background reaper so the per-user rate-limit map does not grow forever.

The interesting parts are the seams: identity via an extractor, limits via middleware, and
an error type that maps failures to statuses without leaking the database.

## Interface

| route | auth | handler | notes |
|-------|------|---------|-------|
| `POST /login` | — | `login` | 200 + `{token, token_type}`; 401 on bad credentials |
| `GET /notes` | — | `list_notes` | ordered by id; unpaginated on purpose (see What breaks) |
| `POST /notes` | `Claims` + limiter | `create_note` | 200 + the created `Note`; 429 with `Retry-After` |
| `GET /whoami` | `Claims` + limiter | `whoami` | echoes the verified `sub` |

```rust
AppState { jwt_secret: Arc<String>, db: SqlitePool, limiter: Arc<SlidingWindowLimiter> }
Claims   { sub, exp, iat, token_type }          // token_type stops access/refresh confusion
AppError { MissingCredentials(400), InvalidCredentials(401), InvalidToken(401),
           TokenCreation(500), Db(500) }        // IntoResponse → JSON {"error": ...}
```

## Why this design

1. **Identity as an extractor, limits as middleware.** A handler that takes `claims: Claims`
   documents its own auth requirement and cannot forget to check it; the rate limit is a
   `route_layer` on the *protected sub-router* so it applies to every protected route at
   once — and, just as importantly, **not** to `/login` (otherwise a rate-limited user can
   never log back in). Rejected alternative: middleware for both. It works, but then the
   handler signature no longer says who the caller is.
2. **`FromRequestParts`, not `FromRequest`.** Auth needs headers only, so taking `&mut Parts`
   leaves the body untouched for `Json<NewNote>`. A `FromRequest` extractor would consume
   the body and the handler could no longer parse it without buffering it manually.
3. **One `AppError` enum instead of `anyhow`.** `anyhow::Error` is not `IntoResponse` and
   loses the variant you need to map to a status; the enum keeps every failure distinguishable
   *and* deliberately drops the SQL error at the boundary, so a 500 cannot leak schema
   details. Rejected alternative: returning bare `StatusCode` — no error body, and no
   difference between "missing" and "invalid" credentials.
4. **`INSERT … RETURNING id` instead of `last_insert_rowid()`.** One round trip and no race
   with another connection inserting in between. The cost is a SQLite ≥ 3.35 floor, which is
   fine for a SQLite-backed toy and worth naming in an interview.
5. **Schema in a shared `init_db`, and tests on `sqlite::memory:`.** The server and the tests
   run the *same* DDL, so a test cannot pass against a schema production does not create.
   `max_connections(1)` is mandatory: an in-memory database lives inside its connection, and
   a second pooled connection would silently open a different empty one.

## Complexity

| operation | time | space |
|-----------|------|-------|
| login | O(1) DB lookup + one HMAC | O(1) |
| `GET /notes` | O(n) rows returned | O(n) response |
| `POST /notes` | O(log n) insert (id index) | O(1) |
| rate-limit check | O(1) amortised — one `VecDeque` push/pop per request | O(users × limit) |
| `prune` | O(users) | — |

The limiter is the structure with a real memory profile: a ring buffer of timestamps per
user, so the footprint is bounded by `users × limit` and the reaper exists to make "users"
not mean "everyone who ever logged in".

## What breaks

- **The rate-limit slot is consumed even when the insert fails.** The check runs in
  middleware, the write happens in the handler, and they are not atomic. Usually acceptable
  (limits are on *attempts*), but it is the first thing a reviewer should ask about.
- **The limiter is per process.** Two replicas give an attacker twice the budget; the honest
  fix is a Redis-backed counter, not a bigger window.
- **`/login` is unlimited here.** A deliberate simplification so a rate-limited user can log
  back in — in production it needs its own per-IP *and* per-username limit, because brute
  force does not need a valid token.
- **Plaintext passwords and a fallback secret.** `JWT_SECRET` silently falls back to
  `"dev-only-change-me"`, which means a deployment that forgets the variable accepts forged
  tokens. Production: fail fast at startup, hash with argon2id, compare in constant time.
- **`GET /notes` has no pagination.** `SELECT … ORDER BY id` on a large table is an OOM
  waiting to happen; cursors (`WHERE id > ?`) beat offsets once rows are deleted.
- **Expiry without an injected clock.** `Claims::new` calls `Utc::now()`, so expiry tests
  either sleep or assert on a range; a `Clock` trait makes them exact.
- **In-memory SQLite does not reproduce WAL behaviour.** The tests exercise SQL and handlers,
  not the `_journal_mode=WAL&_busy_timeout=5000` connection string — that needs a file.
- **Graceful shutdown handles SIGINT only.** Kubernetes sends SIGTERM, and there is no
  timeout, so one hung request blocks a deploy.

## Follow-ups

1. **Hash and verify passwords** (`argon2`) and add a login rate limit keyed on both IP and
   username — the two changes that would make this safe to expose.
2. **Pagination** with a cursor, plus a `limit` cap, and a test that a cursor past the last
   row returns an empty page rather than an error.
3. **HTTP-level tests** with `tower::ServiceExt::oneshot` over `app`, asserting the 401/429
   status codes and the `Retry-After` header — the handlers are tested directly today.
4. **Refresh tokens and revocation** (`jti` + short access TTL), which is also where `kid`
   and RS256 start to matter.
5. **Compile-time-checked SQL**: `sqlx::query!` against a `DATABASE_URL`, replacing the
   stringly queries that a rename can silently break.

## Tests

Nine, all runnable offline with `cargo test`:

- `ring::tests::*` (5) — eviction order, wraparound, exactly-once `Drop`, the limiter
  rejecting the third call, and the length accessors.
- `schema_setup_is_idempotent` — a second `init_db` must not duplicate the seed.
- `login_mints_a_token_only_for_known_credentials` — the minted token is decoded with the
  state secret and checked field by field; wrong password and unknown user both give
  `InvalidCredentials`.
- `create_note_stores_the_signed_author_and_list_notes_reads_it_back` — the author comes from
  the claims, not the payload, and `RETURNING id` yields the new row id.
- `a_missing_table_surfaces_as_a_generic_database_error` — a dropped table becomes `Db`, not
  a leaked SQL message.

## Drills

[`D10`](../../README.md#d10--sqlx-layer-with-a-transaction) in
[§5](../../README.md#5-theory-drills).

## Provenance

The `system_backend_prep` sketch: 490 lines of handler code and a 400-line ring buffer, with
**no dependency section at all**, which is why `verify.sh` skipped it. The manifest now names
axum, axum-extra, chrono, jsonwebtoken, serde, serde_json, sqlx and tokio; the schema moved
into `init_db` so tests share it; four SQL tests joined the five ring tests; the empty,
unreferenced `src/dummy.rs` is gone. The original task statement (`POST /users` with a
`{name, age}` payload and its validation rules) is preserved in
[`reference/rocket_post_users.rs`](reference/rocket_post_users.rs).
