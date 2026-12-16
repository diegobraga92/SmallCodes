# 035 — URL shortener service

**Time:** 60 min · **Topics:** Axum, state, base62, aliases, redirects, API errors

## Problem

Implement an in-memory URL shortener and a small Axum service around it in
`src/lib.rs`.

Required public API:

```rust
pub fn encode_base62(value: u64) -> String;

pub struct Shortened { pub code: String, pub url: String }
pub enum ShortenError { InvalidUrl, InvalidAlias, AliasTaken }

pub struct Shortener { /* ... */ }
impl Shortener {
    pub fn new() -> Self;
    pub fn shorten(&self, url: &str, alias: Option<&str>) -> Result<Shortened, ShortenError>;
    pub fn resolve(&self, code: &str) -> Option<String>;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
}

pub struct AppState { /* wraps Shortener */ }
pub fn app(state: AppState) -> Router;
```

Rules:

- `encode_base62` uses the alphabet `0-9a-zA-Z` and encodes `0` as `"0"`.
- A URL is trimmed, must be at most 2048 chars, start with `http://` or
  `https://`, have a non-empty host part, and contain no whitespace/control
  characters; otherwise `ShortenError::InvalidUrl`.
- An alias is optional; when present it is trimmed and must be 1–32 ASCII
  letters/digits/`-`/`_`, and must not be `shorten` (reserved route);
  otherwise `ShortenError::InvalidAlias`. A taken alias returns
  `ShortenError::AliasTaken`.
- Auto-generated codes are base62 of an incrementing counter starting at 1,
  skipping codes that collide with an existing alias/code.
- `resolve` returns the original URL for a known code.

Routes:

| Method | Path | Behaviour |
|--------|------|-----------|
| POST | `/shorten` | Body `{"url": "...", "alias": "optional"}`. Success `201 {"code","url"}`. Invalid URL/alias `422`; alias conflict `409`; JSON body `{"error","message"}`. |
| GET | `/{code}` | Known code returns a redirect (`303`) to the original URL; unknown code `404` JSON `{"error":"not_found","message":...}`. |

## Follow-ups

- Why are sequential base62 codes easy to enumerate? Compare with random or
  hash-based codes.
- Which redirect status (`301` vs `302` vs `307` vs `308`) preserves method and
  body, and which do browsers cache?
- How would you handle alias races and auto-code collisions in SQL?
- What changes for custom domains, analytics, or expiry?

## Run

```sh
cd "rust/practices/035 --- url_shortener"
cargo test --offline
```

## Reference

The reference implementation and its tests live in `solution/`; attempt the exercise before looking at them.
