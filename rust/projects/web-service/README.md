# web-service

A complete Axum JSON CRUD service backed by in-memory SQLite through `sqlx`,
with HS256 JWT authentication, a `Repository` trait seam, auth middleware and
request validation.

## Routes

- `GET /health` — public health check.
- `POST /login` — exchange `admin` / `secret` for a JWT.
- Authenticated CRUD on `/items` and `/items/{id}` (list, create, get, delete);
  names are trimmed and limited to 100 characters.

## Run

```sh
cd rust/projects/web-service
cargo test --offline      # drives the router through tower oneshot
cargo run --offline       # listens on http://127.0.0.1:3000
```

Set `JWT_SECRET` to override the development signing key.
