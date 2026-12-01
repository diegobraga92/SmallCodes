# 055 · CRUD endpoint with validation and tests

`POST`, `GET`, `GET /{id}`, `PUT`, `DELETE` over one resource, with validation that reports **every** bad field
in one response, an error type that owns the status-code mapping, and tests that call the router as a service —
no socket, no port, no `sleep`.

## Problem

- `POST /items` → `201` with the stored item, or `422` with `{"error":"validation failed","errors":[…]}` where
  each error is `{"field":"name","message":"must not be empty"}`. The id is assigned by the server.
- `GET /items` → `200` with every item, ordered by id; `GET /items/{id}` → `200` or `404` (the body names the id).
- `PUT /items/{id}` → `200` with the replaced resource, `404` if it never existed (**no upsert**), `422` if the
  body is invalid — and a rejected `PUT` changes nothing.
- `DELETE /items/{id}` → `204` the first time and `404` after that: idempotent in effect, honest in status.
- Validation rules: `name` non-blank after trimming and at most 64 characters; `quantity` in `1..=1000`;
  `price_cents` in `1..=100_000_000`. The name is trimmed once, at the boundary, and stored trimmed.
- Every handler is a thin function over a `Store`; the route table lives in `build_router`, which is what the
  tests build too.

## Interface

```rust
pub struct Item { pub id: u64, pub name: String, pub quantity: u32, pub price_cents: u64 }
pub struct CreateItem { pub name: String, pub quantity: u32, pub price_cents: u64 }
pub struct FieldError { pub field: &'static str, pub message: &'static str }

impl CreateItem { pub fn validate(&self) -> Vec<FieldError>; }

pub enum ApiError { NotFound { id: u64 }, Validation(Vec<FieldError>), StoreUnavailable }
impl IntoResponse for ApiError { /* the only place statuses are chosen */ }

pub struct Store { /* BTreeMap<u64, Item> + next_id */ }
pub struct AppState { /* Arc<Mutex<Store>> */ }

pub fn build_router(state: AppState) -> Router;
```

## Why this design

1. **Validation collects instead of short-circuiting.** `validate` returns `Vec<FieldError>`, so a request with
   a blank name and a zero quantity gets both problems in one `422`. A `Result<(), Error>` that returns the first
   failure makes every client fix its form one round trip at a time, which is the difference between a usable
   API and a guessing game.
2. **`ApiError` + `IntoResponse` is the whole status-code policy.** One `match` decides 404 vs 422 vs 500, so a
   new failure mode is one enum variant and one arm — and it is impossible for a handler to return `200` with an
   error body by accident, which is the classic hand-rolled version of this.
3. **The server assigns the id, and the body cannot override it.** `CreateItem` has no `id` field at all, so a
   client that sends one is ignored by the deserialiser rather than trusted. An endpoint that honours a
   client-supplied id lets any caller overwrite any resource by guessing.
4. **`PUT` replaces and `404`s rather than upserting.** "Create if missing" is what `POST` is for; conflating
   them means a typo in a path silently creates a record, and the caller's next `GET` succeeds against a
   resource that never existed.
5. **A rejected `PUT` writes nothing.** Validation happens before the lock is taken, so a `422` cannot leave a
   half-updated record — which the test checks by reading the resource back after a failed `PUT`.
6. **Delete is idempotent but not silent.** The second `DELETE` is a `404`: the resource is gone either way,
   but a caller retrying after a timeout learns whether *it* was the one that removed it. Returning `204` for
   both is easier and less informative.
7. **The store is a `BTreeMap`, so `GET /items` has a defined order.** Iteration order is part of the API's
   observable behaviour the moment a test asserts on a list, and "whatever the hash map did" is not an order.
8. **`Arc<Mutex<_>>`, not `Mutex<Arc<_>>`.** The router clones the state per request, so the `Arc` is the shared
   handle and the `Mutex` guards a short critical section. A poisoned lock becomes a `500` (`StoreUnavailable`)
   rather than a panic in a handler, because one bug should not take the process down with it.

## Complexity

| operation | cost |
|---|---|
| `POST` | O(log n) insert, plus O(fields) validation |
| `GET /items/{id}` | O(log n) lookup, one clone of the item |
| `GET /items` | O(n) clone of every item — the one op that is linear, and the one that would get pagination first |
| `PUT` / `DELETE` | O(log n) |
| memory | one `Item` per resource (`String` + three scalars) and one lock for the whole store |
| concurrency | one mutex: correct and simple, and the first thing to shard when writes contend |

`GET /items` cloning everything is deliberate: returning references would need the lock held across
serialisation, which turns a read into a stall for every writer. Pagination is the right fix, and the
*Follow-ups* section says so.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Validating one field at a time | the client fixes the form over four round trips | `validation_reports_every_bad_field_at_once` (three errors, one response) |
| A client-supplied id | any caller can overwrite any resource by guessing | `CreateItem` has no `id`; `ids_are_assigned_in_order_and_listing_is_sorted` |
| `PUT` as an upsert | a typo in the path silently creates a resource | `an_unknown_id_is_a_404_with_the_id_in_the_body` ("PUT does not create") |
| Validating after taking the lock | a rejected `PUT` can leave a partially updated record | `update_replaces_the_whole_resource` (the failed `PUT` changed nothing) |
| `204` for a second `DELETE` | a retry cannot tell whether it was the one that deleted | `delete_is_204_then_404` |
| Hand-rolled status codes in each handler | one path returns `200` with an error body | `ApiError::into_response` is the only mapping, exercised by every test |
| Trusting the client's whitespace | `"  widget  "` and `"widget"` are two different resources | `into_item` trims once; the boundary is the deserialiser plus `validate` |
| Testing handlers instead of the router | the routing table, extractors and status codes are never exercised | every test goes through `oneshot` |

## Follow-ups

- **Pagination** on `GET /items`: `?limit=&after=` with a `BTreeMap::range` — the store already has the right
  shape for keyset pagination.
- **`PATCH`** for partial updates, which is what a client actually wants when only the quantity changes; `PUT`
  replacing everything is a deliberate simplification here.
- **A real store** behind the same handlers: `sql_backend_endpoint` (item 057) does exactly that with `sqlx`,
  and the diff between the two items is the point.

## Drills

**D09 · Errors, results and `?`.** The item is that drill applied end to end: `ApiResult<T>` is a type alias, `?`
propagates, and `IntoResponse` is where an error becomes an HTTP answer. Exercise: add a `409 Conflict` for a
duplicate name — the new `ApiError` variant, one arm in `into_response`, one check in `validate` or the store,
and a test. Count the places you had to touch: if it is more than three, the status mapping was not centralised
enough.

## Provenance

Refactored from the `simple_router_axum` crate (item 054's `axum` variant): that crate has one `POST` and one
`GET /users/{id}` over a `HashMap`, no validation, no `PUT`/`DELETE`, and no error type — every status code is
written inline in the handler. This item keeps its shape (`build_router`, `AppState`, `Arc<Mutex<…>>`) and adds
the four missing verbs, the `CreateItem::validate` collector, the `ApiError` → status mapping, the trimmed-name
boundary, and the six `oneshot` tests that make the whole table checkable without a socket.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
