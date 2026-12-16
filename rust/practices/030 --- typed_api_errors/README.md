# 030 — Typed API errors

**Time:** 45 min · **Topics:** error enums, `From`, validation, Axum `IntoResponse`

## Problem

Build the error and validation layer for a small Axum user API in
`src/lib.rs`. Domain validation errors must convert through `?` into an
`ApiError` that renders a consistent JSON error envelope, without leaking
internal details.

Required public API:

```rust
pub struct User { pub id: u32, pub username: String, pub age: u32 }
pub struct CreateUserRequest { pub username: String, pub age: u32 }
pub enum ValidationError { /* username/age variants */ }
pub enum DomainError { Validation(ValidationError), Conflict(String), NotFound(String), Internal(String) }
pub enum ApiError { BadRequest(String), Validation(ValidationError), Conflict(String), NotFound(String), Internal(String) }

pub fn validate_username(raw: &str) -> Result<String, ValidationError>;
pub fn validate_age(age: u32) -> Result<(), ValidationError>;
pub fn app(state: AppState) -> Router;
```

Routes:

| Method | Path | Behaviour |
|--------|------|-----------|
| POST | `/users` | Validate username (trimmed, 3–32 chars, ASCII letters/digits/`_`) and age (13–120). Duplicate usernames (case-insensitive) return `409`; success returns `201` with the user. |
| GET | `/users/{id}` | Parse id into `u32`; malformed id returns `400`, missing user returns `404`, success returns `200`. |

Error envelope: `{ "error": "<code>", "message": "...", "field": "username"|"age" (optional) }`.
Status/code mapping: `400 bad_request`, `422 validation_failed` (with
`field`), `404 not_found`, `409 conflict`, `500 internal_error` with a generic
message.

Implement `From<ValidationError>`, `From<DomainError>` and
`From<std::num::ParseIntError>` for `ApiError`, and `IntoResponse` for
`ApiError`.

## Follow-ups

- Why hide the internal error message in the HTTP response?
- Where would you log the internal error, and what fields would you include?
- How would you extend the envelope for multiple validation failures?
- What is the difference between `400` and `422` for malformed input?

## Run

```sh
cd "rust/practices/030 --- typed_api_errors"
cargo test --offline
```

## Reference

The reference implementation and its tests live in `solution/`; attempt the exercise before looking at them.
