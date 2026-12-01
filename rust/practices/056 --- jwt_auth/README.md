# 056 — JWT authentication (Axum)

## Problem

Protect an endpoint with a bearer token: mint an HS256 JWT, verify it once at the edge, and let
every handler below assume the caller is authenticated. The crate was already named `axum_jwt`;
it contained no JWT at all — an unauthenticated `/notes` list, a non-idempotent `CREATE TABLE` and
`.unwrap()` on every query. This is the token layer the name promises.

## Interface

```rust
mint(secret: &str, subject: &str, now: i64) -> Result<String, Error>
verify(secret: &str, token: &str) -> Result<Claims, Error>

impl FromRequestParts<S> for Claims      // 401 on missing/invalid token
GET /notes                               // protected: only the caller's own rows

Claims { sub: String, exp: usize, iat: usize }
```

## Why this design

1. **Verification in an extractor, not in the handler.** A handler that takes `claims: Claims`
   cannot forget to authenticate, and `FromRequestParts` (rather than `FromRequest`) leaves the
   body available for a `Json<T>` extractor. The alternative — a middleware that inserts claims
   into request extensions — protects whole routers at once but makes the handler signature
   silent about the requirement.
2. **The library checks `exp`, not the app.** `Validation::new(Algorithm::HS256)` rejects expired
   tokens, tokens signed with another key, and tokens claiming another algorithm. Hand-rolled
   checks reliably forget `nbf`, or compare the signature with `==`, or accept `alg: none`.
3. **One error message for every failure.** Bad signature, wrong algorithm and expiry all answer
   `401 {"error": "invalid or expired token"}`: telling a client *which* is a small oracle, and
   none of the three is actionable for a legitimate caller.
4. **No `/login`.** Minting a token from a username alone would enshrine a fake login. The
   credential flow — hashing, comparison, issuance, rate limiting — is item `057`; this item is
   the token mechanics, and `main` prints a token so the protected route can be exercised.
5. **The query filters by `claims.sub`.** Authorisation is not "is the caller logged in" but
   "which rows may the caller see": the SQL binds the *signed* subject, so a client cannot read
   another user's notes by sending someone else's id.

## Complexity

| | |
|---|---|
| `mint` | O(claims) — one HMAC over the header + payload |
| `verify` | O(token) — one HMAC comparison, constant time |
| `GET /notes` | O(rows returned) + one indexed scan |

## What breaks

- **A weak or default secret.** `JWT_SECRET` falls back to `dev-only-change-me` with a warning, so
  a deployment that forgets the variable accepts forged tokens. Production fails fast at startup.
- **HS256 across services.** Every verifier holds the signing key, so one compromised service can
  mint tokens everywhere. RS256 with a `kid` fixes it, at the cost of key distribution.
- **No revocation.** A token is valid until `exp`; there is no `jti` blacklist and no token
  version, so "log out everywhere" is not expressible.
- **No refresh tokens.** A one-hour access token means the user re-authenticates hourly; the
  usual answer is a short access token plus a long refresh token with rotation.
- **`Bearer` prefix is matched exactly.** `bearer <token>` (lower case) is rejected, and so are
  extra spaces — RFC 6750 allows the scheme to be case-insensitive. `axum-extra`'s
  `TypedHeader<Authorization<Bearer>>` is the fix, and it is a dependency the demo does without.
- **No `aud`/`iss`/`kid` in the claims.** A token minted for another service in the same fleet
  would verify here; audience checks are what stop that.
- **Clock leeway.** `Validation` allows 60 s by default, so an "expired" token still works for a
  minute — correct for skew, surprising if you expected exactness.

## Follow-ups

1. **RS256 + `kid`** with a JWKS endpoint, so verifiers never hold the signing key.
2. **Refresh tokens with rotation and a `jti` revocation list** — the pair that makes logout and
   incident response possible.
3. **`TypedHeader<Authorization<Bearer>>`** for RFC-correct parsing, plus a test for
   `bearer`/`BEARER` and stray whitespace.
4. **HTTP-level tests** with `tower::ServiceExt::oneshot` over `app`, asserting 401 without a
   header, 200 with one, and that a token signed by another key is rejected end to end.

## Drills

[`P05`](../../README.md#p05--axum-versus-actix-bake-off) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original was 49 lines of Axum + SQLx with no auth, no tests, a `CREATE TABLE` that failed on a
second run and an `unwrap()` per query. It now mints and verifies HS256 tokens, gates the route
with an extractor, filters rows by the signed subject, and has eight tests: round trip, wrong
secret, expiry, missing header, missing scheme, valid header, idempotent schema and
"another user's notes do not leak". The SQLite/Axum sketch it grew out of stays in
[`reference/`](reference/README.md).
