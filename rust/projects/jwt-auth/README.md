# jwt-auth

An Axum authentication demo covering the full flow: bcrypt password hashing,
access and refresh JWT issuance, validation through a `FromRequestParts`
extractor, and role-based authorization (admin vs user).

## Run

```sh
cd rust/projects/jwt-auth
cargo run --offline
```

See the comment header in `src/main.rs` for the endpoints and demo credentials.
