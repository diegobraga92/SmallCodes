# 054 — Simple router, in axum and actix

## Problem

One route table — `POST /users` and `GET /users/{id}` — implemented twice, once per framework.
The point is that the *shape* of a router is framework-independent while the plumbing (extractors,
state, testing) is not, so the comparison is only honest if both halves actually run.

## Interface

| Part | Crate | Framework | What it shows |
|------|-------|-----------|---------------|
| `axum/` | `simple_router_axum` | axum 0.8 | `Router` composition, `Path`/`Json`/`State` extractors, `tower::ServiceExt::oneshot` tests |
| `actix/` | `simple_router_actix` | actix-web 4 | `#[get]`/`#[post]` attributes, `web::Path`, per-worker `App` factory, `test::init_service` tests |

```rust
// axum
build_router(AppState) -> Router              // /users (POST), /users/{id} (GET)
struct AppState { users: Arc<Mutex<HashMap<u64, User>>> }

// actix
#[get("/users/{id}")] async fn get_user(web::Path<String>) -> impl Responder
HttpServer::new(|| App::new().service(get_user).service(post_user))
```

Both crates are standalone, so they build and test independently:

```sh
cargo test --offline --manifest-path "054 --- simple_router/axum/Cargo.toml"
cargo test --offline --manifest-path "054 --- simple_router/actix/Cargo.toml"
```

## Why this design

1. **The route table is a function, not `main`.** `build_router(state)` returns a `Router`, so a
   test calls `oneshot` on exactly what the server serves; actix's equivalent is the `App` factory
   the test rebuilds. Without that split the only way to test is to bind a port.
2. **State: cloned per request versus built per worker.** axum passes `State` by clone (cheap: the
   map is behind an `Arc`), so one map is shared by every request. actix constructs one `App` per
   *worker thread*, so the same sharing needs `web::Data` or an explicit `Arc` — which is why the
   actix half here is stateless: adding state is the exercise below, and the mechanism differs.
3. **Typed extractors decide the status code.** `Path<u64>` makes `/users/abc` a 400 before the
   handler runs, while actix's `web::Path<String>` accepts anything and answers 200 with garbage.
   The same route with a different contract, and both are asserted.
4. **Ids are `max + 1`, not `len + 1`.** They agree until the first delete or failed insert, after
   which `len + 1` reuses an id and silently overwrites a user. A real store uses a sequence; this
   is the in-memory approximation that cannot collide.

## Complexity

| | |
|---|---|
| route matching | O(path segments) in both — axum a radix tree, actix a resource map |
| per request | O(1), plus one mutex acquisition for the map |
| space | O(users) |

## What breaks

- **`len + 1` ids.** The bug this file used to have: correct until the first delete, then a
  collision that silently replaces a user.
- **A method mismatch is a 404, not a 405.** `GET /users` is not a route in the actix half
  (`#[post("/users")]` only), so it answers 404 — asserted, because it is exactly the kind of
  difference that surprises people moving between frameworks.
- **Actix needs per-worker state.** A real store must be `web::Data`-wrapped or `Arc`ed; forgetting
  that gives each worker its own empty map, a bug that presents as data loss.
- **Mutex poisoning** is recovered with `into_inner` in both halves: a panicking handler must not
  wedge the map.
- **No validation.** `name` may be empty and ids are unbounded; that is `055`'s job.
- **No pagination, auth or persistence** — `055`, `056` and `057`, in that order.

## Exercise

1. Implement `GET /users` (list) in both crates against the same `UserRepository` shape; keep
   routing and handling in separate functions.
2. Give the actix half shared state (`web::Data<Mutex<HashMap<..>>>`) and prove with a test that two
   requests served by one app see the same map.
3. Add a 404 and a 400 path, and assert the status from a test — not from a manual `curl`.
4. Run [`P05`](../../README.md#p05--axum-versus-actix-bake-off) (`P05 · Axum versus Actix
   bake-off`) in [§5](../../README.md#5-theory-drills) and argue aloud which you would pick
   for a small internal service, and why the answer might differ for a team of five.

## Where this leads

055 (CRUD endpoint) refactors the axum half into a validated, tested endpoint. 056 (JWT) adds
authentication to it; 058 (repository DI) replaces the in-memory map with a trait object.

## Drills

[`D09`](../../README.md#d09--axum-crud-extractors-tower-tests) and
[`P05`](../../README.md#p05--axum-versus-actix-bake-off) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original was two `main.rs` files with a header comment, no tests, no state in the actix half and
`len + 1` ids in the axum half — while the README claimed `oneshot` and `#[actix_web::test]` tests
that did not exist. Both crates now carry in-process tests (five and three), axum ids cannot
collide, the actix route table is asserted as a 404 for the method it does not serve, and the
framework comparison above is what the item is for. The original single-file actix sketch stays in
[`reference/`](reference/README.md).
