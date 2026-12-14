# 027 — JWT issuing and verification

**Time:** 40 min · **Topics:** JWT, HS256, serde, expiry, authentication

## Problem

Implement `JwtConfig` in `src/lib.rs` using the `jsonwebtoken` crate:

- `Claims { sub: String, exp: usize }` where `exp` is Unix seconds.
- `JwtConfig::new(secret)` stores the HMAC secret.
- `issue(subject, exp)` signs an HS256 token carrying the claims and returns an
  error if signing fails.
- `verify(token)` validates signature, algorithm (HS256), and expiry, returning
  the claims.
- Tokens with a tampered payload/signature, a different secret, or an expiry in
  the past must be rejected.

This is the auth core only: no database, routes, or password store.

## Follow-ups

- What is the difference between HS256 and RS256, and when do you need each?
- Why should JWT expiry be short, and how would you add refresh tokens?
- How do you revoke a token before its `exp` without server-side state?

## Run

```sh
cd "rust/practices/027 --- jwt_auth"
cargo test --offline
```

## Reference

The reference implementation and its tests live in `solution/`; attempt the exercise before looking at them.
