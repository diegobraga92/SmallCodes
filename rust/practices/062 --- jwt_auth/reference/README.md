# reference — non-compiled single-file sketch

`dummy_axum_jwt_sqlite.rs` is the 10 KB single-file Axum + JWT + SQLite demo that both this item
and `057` grew out of: `POST /login` issues a token, `POST /notes` is protected, `GET /whoami` echoes
the `sub` claim, `GET /notes` is deliberately public — all in one file, with `axum_extra` typed
headers and a static `Validation`.

It is **not compiled here**, on purpose:

- it has no manifest of its own (no `Cargo.toml` anywhere above it), so nothing builds it;
- it needs `axum-extra`, which the item's crate does not depend on — the item parses the
  `Authorization` header by hand precisely so that dependency is not required;
- it is a "works in a 40-minute interview" answer, not a tested artefact.

Read it for the shape of the all-in-one version — the item is the split, tested version: the token
layer in `../src/main.rs`, the SQL layer in `057 --- sql_backend_endpoint/src/`, and the
`schema_is_idempotent` test that the sketch's bare `CREATE TABLE` fails.
