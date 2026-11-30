# 054 --- simple_router

One number, two runnable routers — the point of the exercise is that the *shape* of a
route table is framework-independent and only the handler plumbing differs.

| Part | Crate | Framework | What it shows |
|------|-------|-----------|---------------|
| `axum/` | `simple_router_axum` | axum 0.8 | `Router` nesting, `Path` extractors, `tower::ServiceExt::oneshot` tests |
| `actix/` | `simple_router_actix` | actix-web 4 | `web::resource` scopes, `#[actix_web::test]`, per-worker state |

Both crates are standalone (each has its own `Cargo.toml` and lockfile), so they build
independently and offline:

```sh
cargo test --offline --manifest-path "054 --- simple_router/axum/Cargo.toml"
cargo test --offline --manifest-path "054 --- simple_router/actix/Cargo.toml"
```

## Exercise

1. Implement `GET /users/:id` and `GET /users` in both crates against one shared
   `UserRepository` shape; keep routing and handling in separate functions.
2. Add a 404 and a 400 path, and assert the status code from a test — not from a manual
   `curl`.
3. Run `P05 · Axum versus Actix bake-off` in [`../../theory_drills.md`](../../theory_drills.md)
   and explain aloud which one you would pick for a small internal service, and why the
   answer might differ for a team of five.

## Where this leads

055 (CRUD endpoint) refactors the axum half into a validated, tested endpoint. 056 (JWT)
adds authentication to it; 058 (repository DI) replaces the in-memory repository with a
trait object.
