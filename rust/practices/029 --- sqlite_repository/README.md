# 029 — SQLite note repository

**Time:** 60 min · **Topics:** sqlx, sqlite, transactions, unique constraints, pagination

## Problem

Implement an async `NoteRepository` in `src/lib.rs` backed by SQLite with
`sqlx`. Tests use an in-memory database (`sqlite::memory:`); configure the pool
with `max_connections(1)` so every query sees the same database.

Required public API:

```rust
pub struct Note { pub id: i64, pub title: String, pub body: String, pub created_at: i64 }
pub struct NewNote { pub title: String, pub body: String, pub created_at: i64 }
pub enum CreateError { InvalidInput(&'static str), DuplicateTitle(String), Db(sqlx::Error) }

impl NoteRepository {
    pub async fn connect(url: &str) -> Result<Self, sqlx::Error>;
    pub async fn migrate(&self) -> Result<(), sqlx::Error>;
    pub async fn create(&self, input: NewNote) -> Result<Note, CreateError>;
    pub async fn create_many(&self, inputs: Vec<NewNote>) -> Result<Vec<Note>, CreateError>;
    pub async fn get(&self, id: i64) -> Result<Option<Note>, sqlx::Error>;
    pub async fn list_page(&self, limit: u32, offset: u32) -> Result<Vec<Note>, sqlx::Error>;
    pub async fn update_body(&self, id: i64, body: &str) -> Result<bool, sqlx::Error>;
    pub async fn delete(&self, id: i64) -> Result<bool, sqlx::Error>;
}
```

Schema and semantics:

- `notes(id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL UNIQUE, body TEXT NOT NULL, created_at INTEGER NOT NULL)`.
- `create` trims title/body; rejects an empty title or a title longer than 200
  characters with `CreateError::InvalidInput`; a uniqueness violation maps to
  `CreateError::DuplicateTitle(title)`.
- `create_many` runs in one transaction: any validation, duplicate or database
  error rolls back every insert from the batch.
- `get` returns `None` when the id is missing.
- `list_page` orders by `id ASC`, applies `LIMIT`/`OFFSET`, and clamps `limit`
  to `1..=100`.
- `update_body` trims the body and returns `true` only when a row changed.
- `delete` returns `true` only when a row was removed.

## Follow-ups

- Why is `UNIQUE` plus error classification safer than a `SELECT` before `INSERT`?
- Why roll back explicitly before returning a batch error? What does dropping a
  transaction do in `sqlx`?
- How would you add an index and keyset pagination for a large table?
- How would the insert and conflict handling change on PostgreSQL?

## Run

```sh
cd "rust/practices/029 --- sqlite_repository"
cargo test --offline
```

## Reference

The reference implementation and its tests live in `solution/`; attempt the exercise before looking at them.
