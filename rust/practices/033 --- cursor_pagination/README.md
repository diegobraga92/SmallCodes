# 033 — Cursor pagination

**Time:** 45 min · **Topics:** pagination, keyset cursors, stable ordering, validation

## Problem

Implement deterministic cursor-based pagination over an in-memory collection in
`src/lib.rs`.

Required public API:

```rust
pub struct Item { pub id: u64, pub score: i64, pub name: String }
pub struct PageParams { pub limit: usize, pub cursor: Option<String>, pub min_score: Option<i64> }
pub struct Page<T> { pub items: Vec<T>, pub next_cursor: Option<String> }
pub enum PageError { InvalidLimit(usize), InvalidCursor(String) }

pub fn encode_cursor(score: i64, id: u64) -> String;
pub fn decode_cursor(cursor: &str) -> Result<(i64, u64), PageError>;
pub fn paginate(items: &[Item], params: &PageParams) -> Result<Page<Item>, PageError>;
```

Semantics:

- Ordering is `score` descending, then `id` ascending.
- `min_score` filters items before cursor/limit handling.
- `limit` must be `1..=100`, otherwise `PageError::InvalidLimit(limit)`.
- A cursor encodes the last item's `(score, id)` key as `"<score>:<id>"`.
  The next page contains only items strictly after that key in the sort order:
  `item.score < cursor.score` or `item.score == cursor.score && item.id > cursor.id`.
  This keyset comparison must keep working even if the cursor item is no
  longer present in `items`.
- `next_cursor` is `Some(encode_cursor(last.score, last.id))` only when more
  matching items exist after the returned slice; otherwise `None`.
- Malformed cursors return `PageError::InvalidCursor(raw)`.
- An empty result returns no items and `next_cursor: None`.

## Follow-ups

- Compare keyset pagination with `OFFSET` for deep pages and concurrent writes.
- What indexes support this ordering and cursor predicate?
- How would you make the cursor opaque/tamper-proof for a public API?
- What happens to pagination when the sort key changes while paging?

## Run

```sh
cd "rust/practices/033 --- cursor_pagination"
cargo test --offline
```

## Reference

The reference implementation and its tests live in `solution/`; attempt the exercise before looking at them.
