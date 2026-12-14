# 028 — JSON CRUD HTTP endpoint

**Time:** 60 min · **Topics:** axum, serde, state, status codes, tower tests

## Problem

Implement a small JSON HTTP API in `src/lib.rs` with Axum, backed by an
injectable `Repository` trait and an in-memory implementation.

Routes and contract:

| Method | Path | Behaviour |
|--------|------|-----------|
| GET | `/health` | `200 OK`, body `ok` |
| GET | `/items` | `200 OK`, JSON array ordered by id |
| POST | `/items` | `{"name": "..."}`; trim, reject empty or >100 chars with `422`; success returns `201` with the item |
| GET | `/items/{id}` | `200` with item or `404` |
| DELETE | `/items/{id}` | `204` or `404` |

Use `Arc<dyn Repository>` in `AppState` and `MemoryRepo` for tests. Handlers
return `StatusCode` on storage errors. No SQL, no auth: keep the router thin.

## Follow-ups

- Why is the `Repository` trait useful even when tests use memory?
- What changes if validation becomes async or needs a database uniqueness check?
- How would you add pagination or an `ETag` to `GET /items`?

## Run

```sh
cd "rust/practices/028 --- http_json_endpoint"
cargo test --offline
```

## Reference

The reference implementation and its tests live in `solution/`; attempt the exercise before looking at them.
