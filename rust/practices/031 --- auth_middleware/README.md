# 031 — Auth middleware and extractor

**Time:** 60 min · **Topics:** axum middleware, extractors, JWT, Argon2, RBAC

## Problem

Implement JWT authentication around a small Axum API in `src/lib.rs`:
password hashing/verification with Argon2, token issuing/verification with
HS256, a bearer-token middleware, an `AuthUser` extractor, and role checks.

Required public API:

```rust
pub enum Role { User, Admin }
pub struct Claims { pub sub: String, pub role: Role, pub iat: u64, pub exp: u64 }
pub struct StoredUser { pub username: String, pub password_hash: String, pub role: Role }
pub struct AuthUser { pub username: String, pub role: Role }
pub enum AuthError { InvalidCredentials, MissingToken, InvalidToken, TokenExpired, Forbidden, Internal(String) }

pub fn hash_password(password: &str) -> Result<String, AuthError>;
pub fn verify_password(password: &str, hash: &str) -> bool;
pub fn issue_token(secret: &str, subject: &str, role: Role, ttl_secs: u64) -> Result<String, AuthError>;
pub fn issue_token_at(secret: &str, subject: &str, role: Role, issued_at: u64, ttl_secs: u64) -> Result<String, AuthError>;
pub fn verify_token(token: &str, secret: &str) -> Result<Claims, AuthError>;
pub fn app(state: AppState) -> Router;
```

Routes:

| Method | Path | Behaviour |
|--------|------|-----------|
| POST | `/login` | `{"username","password"}`; verify password, return `200 {"token","token_type":"Bearer"}`. Bad credentials return `401 invalid_credentials` without revealing whether the user exists. |
| GET | `/me` | Protected; returns `200 {"username","role"}`. Missing/invalid/expired bearer token returns `401` (`missing_token`, `invalid_token`, `token_expired`). |
| GET | `/admin` | Protected + admin-only; `Admin` gets `200`, `User` gets `403 forbidden`. |

Implement `FromRequestParts<AppState>` for `AuthUser`: the middleware
validates the `Authorization: Bearer <token>` header, inserts the user into
request extensions, and the extractor reads it (returning `401` if absent).
Expired JWTs must map to `TokenExpired`; other decode failures to
`InvalidToken`. Error responses are JSON `{"error","message"}`.

## Follow-ups

- Why is Argon2 preferred over fast hashes such as SHA-256 for passwords?
- Why use a constant response shape for unknown users and wrong passwords?
- What happens if the JWT secret rotates? How would you support `kid`?
- Where should refresh tokens, revocation, and logout live?
- Why does the extractor reject unprotected routes even though a handler could
  parse the header itself?

## Run

```sh
cd "rust/practices/031 --- auth_middleware"
cargo test --offline
```

## Reference

The reference implementation and its tests live in `solution/`; attempt the exercise before looking at them.
