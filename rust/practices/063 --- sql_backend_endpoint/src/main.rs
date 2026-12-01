//! Axum + JWT + SQLite + per-user sliding-window rate limiting.
//!
//! SIMPLE: HTTP layer only. All the interesting logic lives in `ring.rs`.
//! The server does three jobs:
//!   1. `/login` — verify credentials, mint a JWT.
//!   2. Protected routes — extract & validate JWT, apply rate limit, run handler.
//!   3. Keep SQLite healthy (WAL mode, graceful shutdown, background reaper).
//!
//! PROD gaps (see inline markers):
//!   - plaintext passwords          → use argon2
//!   - hardcoded fallback secret    → panic if JWT_SECRET is missing
//!   - HS256 only, no kid/aud/iss   → for multi-service, RS256 + rotation
//!   - no revocation                → short-lived access + refresh tokens
//!   - no CORS / TLS / tracing      → add `tower-http` layers
//!   - `.unwrap()` all over main    → `anyhow::Result` + `?`
//!   - single-node only             → Redis-backed limiter for HA

mod ring;

use std::sync::Arc;
use std::time::Duration;

use axum::{
    extract::{FromRef, FromRequestParts, Request, State},
    http::{header::RETRY_AFTER, request::Parts, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, RequestPartsExt, Router,
};
use axum_extra::{
    headers::{authorization::Bearer, Authorization},
    TypedHeader,
};
use chrono::{Duration as ChronoDuration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};

use ring::SlidingWindowLimiter;

// ─────────────────────────────────────────────────────────────────────
// JWT claims
// ─────────────────────────────────────────────────────────────────────
//
// SIMPLE: A JWT is three base64-encoded JSON blobs (header.payload.signature)
// glued with dots. The *payload* is what we put here. It's **signed**, not
// encrypted — anyone with the token can decode and read it. The signature
// guarantees it hasn't been tampered with.
//
// PROD / Q&A:
//   Q: What fields must every JWT have?
//   A: `exp` (expiration) is the only mandatory one for safety. `sub` (subject),
//      `iat` (issued at), `nbf` (not before) are strongly recommended.
//   Q: Why include `iat`?
//   A: It lets verifiers reject tokens issued in the future (clock skew),
//      and lets you implement "invalidate all tokens issued before <t>" for
//      emergency revocation.
//   Q: What's missing here that real systems have?
//   A: `aud` (audience — which service is this token for?), `iss` (issuer),
//      `kid` (key id — enables signing-key rotation without breaking tokens),
//      and often `jti` (token id for a blacklist / replay protection).
//      Also: HS256 (symmetric) should become RS256/ES256 in a microservice
//      setup, so every service can verify without holding the signing key.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String,         // subject = user id
    pub exp: i64,            // expiry (Unix seconds)
    pub iat: i64,            // issued-at
    pub token_type: String,  // "access" vs "refresh" — prevents type confusion
}

impl Claims {
    fn new(user_id: String, ttl: ChronoDuration) -> Self {
        let now = Utc::now();
        Self {
            sub: user_id,
            // PROD: don't use `Utc::now()` directly — inject a clock so tests
            // can freeze time. The `Clock` trait from `tracing` or a custom
            // wrapper lets you test expiry deterministically.
            exp: (now + ttl).timestamp(),
            iat: now.timestamp(),
            token_type: "access".into(),
        }
    }
}

// ─────────────────────────────────────────────────────────────────────
// Shared application state
// ─────────────────────────────────────────────────────────────────────
//
// SIMPLE: `AppState` is cloned once per request by Axum's `State` extractor.
// Every field is cheap to clone: `Arc<String>` is a refcount bump,
// `SqlitePool` is internally `Arc`'d, `Arc<Limiter>` is one refcount.
//
// PROD: The JWT secret should come from an env var or secrets manager — the
// fallback to `"dev-only-change-me"` in `main` is a footgun. Fail-fast at
// startup if it's missing. Also: rotate the secret periodically (needs `kid`).
#[derive(Clone)]
pub struct AppState {
    pub jwt_secret: Arc<String>,
    pub db: SqlitePool,
    pub limiter: Arc<SlidingWindowLimiter>,
}

// ─────────────────────────────────────────────────────────────────────
// Application error type
// ─────────────────────────────────────────────────────────────────────
//
// SIMPLE: One enum for every failure. Axum requires the extractor's rejection
// type to implement `IntoResponse`; this enum does so by mapping each variant
// to an HTTP status + JSON body.
//
// PROD / Q&A:
//   Q: Why not just return `StatusCode` from handlers?
//   A: Because you lose the distinction between "missing token" (400) and
//      "bad token" (401), and you can't attach structured error bodies.
//   Q: Why not `anyhow::Error`?
//   A: `anyhow` isn't `IntoResponse`, and it loses the pattern-matching you
//      need to map error kinds to status codes. `thiserror` would be the
//      production choice for a real crate — it auto-generates the `Display`
//      impl and reduces boilerplate. Here I wrote it by hand to keep the file
//      self-contained.
//   Q: Why doesn't this carry the underlying DB error?
//   A: Deliberate — leaking DB details to clients is an information leak.
//      In production you'd log the real error with `tracing::error!` and
//      return the generic one to the client.
#[derive(Debug)]
pub enum AppError {
    MissingCredentials,
    InvalidCredentials,   // present but wrong
    InvalidToken,
    TokenCreation,
    Db,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            AppError::MissingCredentials => (StatusCode::BAD_REQUEST,  "missing credentials"),
            AppError::InvalidCredentials => (StatusCode::UNAUTHORIZED, "invalid credentials"),
            AppError::InvalidToken       => (StatusCode::UNAUTHORIZED, "invalid or expired token"),
            AppError::TokenCreation      => (StatusCode::INTERNAL_SERVER_ERROR, "could not create token"),
            AppError::Db                 => (StatusCode::INTERNAL_SERVER_ERROR, "database error"),
        };
        (status, Json(json!({ "error": msg }))).into_response()
    }
}

// ─────────────────────────────────────────────────────────────────────
// JWT extractor
// ─────────────────────────────────────────────────────────────────────
//
// SIMPLE: When a handler takes `claims: Claims` as a parameter, Axum runs this
// code first. If it returns `Err`, the handler never executes and the error
// becomes an HTTP response.
//
// We implement `FromRequestParts` (not `FromRequest`) because auth doesn't
// need the request *body* — it only needs headers. This leaves the body
// available for the handler (e.g. `Json<NewNote>` can still be parsed).
//
// PROD / Q&A:
//   Q: Extractor vs middleware for auth — which is better?
//   A: Extractors are per-handler and self-documenting (the signature says
//      "I need auth"). Middleware is better for protecting an entire
//      sub-router with one line. This codebase uses *both*: the extractor for
//      identity, the middleware for rate limiting. That's the right split.
//   Q: Where do you get the secret from?
//   A: `AppState` via `FromRef`. In a library crate, you'd expose a
//      `trait HasJwtSecret` so the extractor is generic over any state.
impl<S> FromRequestParts<S> for Claims
where
    S: Send + Sync,
    AppState: FromRef<S>,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        // SIMPLE: `TypedHeader<Authorization<Bearer>>` parses
        // `Authorization: Bearer <token>` per RFC 6750. If the header is
        // missing or the scheme isn't Bearer, we get an error here.
        //
        // PROD: This is exactly why we use `TypedHeader` instead of string
        // splitting — hand-rolled parsing misses case-insensitive schemes,
        // extra whitespace, etc.
        let TypedHeader(Authorization(bearer)) = parts
            .extract::<TypedHeader<Authorization<Bearer>>>()
            .await
            .map_err(|_| AppError::MissingCredentials)?;

        let app = AppState::from_ref(state);

        // SIMPLE: `decode` does three things at once:
        //   1. Splits the token into its three dot-separated parts.
        //   2. Recomputes the HMAC signature and compares — fails on mismatch.
        //   3. Deserialises the payload into `Claims` and checks `exp`.
        //
        // PROD: `Validation::default()` is fine for HS256, but in a real
        // system you'd also:
        //   - set `validation.leeway = 30` (seconds) to tolerate clock skew
        //   - set `validation.set_audience(&["my-api"])` and `set_issuer(...)`
        //   - verify `token_type == "access"` here (rejecting refresh tokens)
        let data = decode::<Claims>(
            bearer.token(),
            &DecodingKey::from_secret(app.jwt_secret.as_bytes()),
            &Validation::default(),
        )
        .map_err(|_| AppError::InvalidToken)?;

        Ok(data.claims)
    }
}

// ─────────────────────────────────────────────────────────────────────
// Request/response models
// ─────────────────────────────────────────────────────────────────────
#[derive(Serialize, sqlx::FromRow)]
pub struct Note {
    pub id: i64,
    pub author: String,
    pub content: String,
}

#[derive(Deserialize)]
pub struct NewNote { pub content: String }

#[derive(Deserialize)]
pub struct LoginRequest { pub username: String, pub password: String }

#[derive(Serialize)]
pub struct LoginResponse { pub token: String, pub token_type: String }

// ─────────────────────────────────────────────────────────────────────
// Handlers
// ─────────────────────────────────────────────────────────────────────

/// POST /login — verify credentials, mint a JWT.
///
/// PROD / Q&A:
///   Q: How are passwords supposed to be stored?
///   A: Hashed with a slow KDF — **argon2id** is the current recommendation
///      (bcrypt and scrypt are acceptable alternatives). Compare with
///      `argon2::verify_password`, which is constant-time. **Never** store
///      plaintext, and never compare with `==` in production (timing leak).
///   Q: What about rate limiting /login to prevent brute force?
///   A: Yes — either per-IP or per-username. That's why `/login` is on the
///      public router *without* the limiter here (a deliberate simplification
///      so you can still log in when rate-limited elsewhere); in production
///      it *would* be limited separately.
pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, AppError> {
    // SIMPLE: Look up the stored password for this username. `.bind()`
    // parameterises the query — protects against SQL injection.
    // PROD: use `sqlx::query!` (compile-time checked) instead of `query_as`.
    let row: Option<(String,)> =
        sqlx::query_as("SELECT password FROM users WHERE username = ?")
            .bind(&payload.username)
            .fetch_optional(&state.db)
            .await
            .map_err(|_| AppError::Db)?;

    // SIMPLE: Compare. On success, sign a JWT with a 1-hour expiry.
    // PROD: use `argon2::verify_password` here — see doc comment above.
    match row {
        Some((pw,)) if pw == payload.password => {
            let claims = Claims::new(payload.username, ChronoDuration::hours(1));
            let token = encode(
                &Header::default(), // HS256 — see `Claims` PROD notes for RS256
                &claims,
                &EncodingKey::from_secret(state.jwt_secret.as_bytes()),
            )
            .map_err(|_| AppError::TokenCreation)?;
            Ok(Json(LoginResponse { token, token_type: "Bearer".into() }))
        }
        _ => Err(AppError::InvalidCredentials),
    }
}

/// GET /notes — PUBLIC (no `Claims` param, no rate limit).
///
/// PROD: real APIs paginate. `SELECT ... ORDER BY id` on a million-row table
/// is an OOM waiting to happen. Use `?limit=&offset=` or cursor pagination
/// (`WHERE id > ?`).
pub async fn list_notes(State(state): State<AppState>) -> Result<Json<Vec<Note>>, AppError> {
    let notes = sqlx::query_as::<_, Note>("SELECT id, author, content FROM notes ORDER BY id")
        .fetch_all(&state.db)
        .await
        .map_err(|_| AppError::Db)?;
    Ok(Json(notes))
}

/// POST /notes — PROTECTED. The `claims: Claims` parameter triggers the
/// extractor; the rate-limit middleware already ran before this body.
///
/// PROD gaps:
///   - The insert and the rate-limit check aren't atomic. If the DB write
///     fails, the rate-limit slot is still consumed. Usually fine — limits
///     are usually "attempts", not "successes" — but be ready to discuss it.
///   - No body size limit set explicitly. Axum defaults to 2 MB, which is
///     fine but implicit; production code sets `DefaultBodyLimit::max(...)`.
///   - No `Content-Type` strictness; axum's `Json` already 415s wrong types.
pub async fn create_note(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<NewNote>,
) -> Result<Json<Note>, AppError> {
    // SIMPLE: `RETURNING id` makes the insert-and-read-id one atomic round
    // trip (SQLite ≥ 3.35 supports it). Otherwise you'd do INSERT then
    // `last_insert_rowid()`, which races with other connections.
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO notes (author, content) VALUES (?, ?) RETURNING id",
    )
    .bind(&claims.sub)   // author is the *signed* user id — can't be forged
    .bind(&payload.content)
    .fetch_one(&state.db)
    .await
    .map_err(|_| AppError::Db)?;

    Ok(Json(Note { id, author: claims.sub, content: payload.content }))
}

/// GET /whoami — PROTECTED. The simplest authenticated handler.
pub async fn whoami(claims: Claims) -> Json<serde_json::Value> {
    Json(json!({ "sub": claims.sub }))
}

// ─────────────────────────────────────────────────────────────────────
// Rate-limit middleware
// ─────────────────────────────────────────────────────────────────────
//
// SIMPLE: Runs *after* the `Claims` extractor (they're both applied to the
// same sub-router, and axum runs extractors in signature order). That ordering
// is critical: we key on the *verified* user id, so an attacker can't bypass
// the limit by sending a forged `sub`.
//
// Q: Why return `Result<Response, Response>` and not `Response` directly?
// A: Returning `Err(resp)` lets the framework short-circuit — cleaner than
//    always calling `next.run()` and then patching the status.
//
// PROD gaps:
//   - Single-process limiter → two replicas = 2× the real budget. Fix: Redis.
//   - No per-IP bucket. Real systems limit *both* per-user and per-IP; per-IP
//     protects against unauthenticated abusers hitting /login.
//   - No `X-Forwarded-For` / `ConnectInfo` extraction — you'd need it for
//     per-IP limits behind a proxy.
//   - No metrics. `tracing::warn!(user = %claims.sub, "rate limited")` would
//     be one line and huge for debugging.
async fn rate_limit_mw(
    State(state): State<AppState>,
    claims: Claims,   // extractor runs first; guaranteed valid by the time we get here
    req: Request,
    next: Next,
) -> Result<Response, Response> {
    match state.limiter.check(&claims.sub) {
        Ok(()) => Ok(next.run(req).await),
        Err(retry) => {
            // SIMPLE: Build a 429 Too Many Requests with a `Retry-After`
            // header so well-behaved clients back off intelligently.
            // `max(1)` prevents `Retry-After: 0`, which some clients read
            // as "retry immediately" (busy-loop).
            let mut resp = (StatusCode::TOO_MANY_REQUESTS, "rate limited").into_response();
            let secs = retry.as_secs().max(1);
            resp.headers_mut().insert(
                RETRY_AFTER,
                HeaderValue::from_str(&secs.to_string()).unwrap(),
            );
            Err(resp)
        }
    }
}

// ─────────────────────────────────────────────────────────────────────
// main
// ─────────────────────────────────────────────────────────────────────
/// Creates the tables and seeds the demo user. Idempotent on purpose: `IF NOT
/// EXISTS` and `OR IGNORE` make re-runs safe now that the DB persists to disk,
/// and the tests rely on that to call it twice.
///
/// PROD: run `sqlx::migrate!()` at startup instead of inline `CREATE TABLE`, and
/// never ship a hardcoded password -- the seed exists so `cargo run` + `curl
/// /login` work out of the box.
async fn init_db(db: &SqlitePool) -> sqlx::Result<()> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS users (username TEXT PRIMARY KEY, password TEXT NOT NULL)",
    )
    .execute(db)
    .await?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS notes (\
            id INTEGER PRIMARY KEY AUTOINCREMENT, \
            author TEXT NOT NULL, \
            content TEXT NOT NULL)",
    )
    .execute(db)
    .await?;
    sqlx::query("INSERT OR IGNORE INTO users (username, password) VALUES ('alice', 'secret')")
        .execute(db)
        .await?;
    Ok(())
}

#[tokio::main]
async fn main() {
    // ── SQLite setup ────────────────────────────────────────────────
    // SIMPLE: `_journal_mode=WAL` (Write-Ahead Logging) is what lets multiple
    // connections read while one writes. Without WAL, every write blocks every
    // reader — the pool would just be contention. `_busy_timeout=5000` makes
    // competing writers wait up to 5s instead of erroring with SQLITE_BUSY.
    //
    // PROD:
    //   - Multi-node → use Postgres. SQLite is single-machine.
    //   - Run `sqlx::migrate!()` at startup instead of inline `CREATE TABLE`.
    //   - Set `PRAGMA foreign_keys=ON`, `PRAGMA synchronous=NORMAL`.
    //   - Use an absolute path (relative to CWD is fragile).
    let db = SqlitePoolOptions::new()
        .max_connections(5)
        .connect("sqlite://app.db?mode=rwc&_journal_mode=WAL&_busy_timeout=5000")
        .await
        .expect("open sqlite");

    // SIMPLE: Idempotent schema setup, shared with the tests -- one definition,
    // so a test can never pass against a schema the server does not create.
    init_db(&db).await.expect("schema");

    // SIMPLE: 10 requests per user per 60 seconds.
    let limiter = Arc::new(SlidingWindowLimiter::new(10, Duration::from_secs(60)));

    let state = AppState {
        // PROD: `unwrap_or_else` here is dangerous — silently starting with a
        // public secret lets an attacker forge tokens. Use `expect` (fail at
        // startup) or read from a config file / secrets manager.
        jwt_secret: Arc::new(
            std::env::var("JWT_SECRET").unwrap_or_else(|_| "dev-only-change-me".into()),
        ),
        db,
        limiter: limiter.clone(),
    };

    // ── Router composition ─────────────────────────────────────────
    // SIMPLE: two sub-routers merged:
    //   protected — gets the rate-limit middleware
    //   public    — does NOT (so /login is never rate-limited here)
    //
    // Q: `route_layer` vs `layer` in Axum 0.8?
    // A: `layer` applies to the sub-router *at request time*, and when you
    //    `merge(...)` two routers, `layer` from one only applies to its own
    //    routes — but `route_layer` only attaches to routes registered *before*
    //    it in the builder. The safe mental model: apply `route_layer` on the
    //    sub-router BEFORE merging, so it's baked into that router only.
    //    A common interview gotcha is applying `layer` on the merged router —
    //    that rate-limits /login too, locking out unauthenticated users.
    let protected = Router::new()
        .route("/whoami", get(whoami))
        .route("/notes", post(create_note))
        .route_layer(middleware::from_fn_with_state(state.clone(), rate_limit_mw));

    let public = Router::new()
        .route("/login", post(login))
        .route("/notes", get(list_notes));

    let app = public.merge(protected).with_state(state);

    // ── Background reaper ──────────────────────────────────────────
    // SIMPLE: Without this, the per-user `HashMap` grows forever — one key
    // per distinct user, retained long after they leave. `prune()` drops
    // idle keys every 60 seconds.
    //
    // PROD:
    //   - Use `interval_at` with an initial 60s delay (`interval` fires
    //     immediately at t=0, which is harmless but noisy).
    //   - Use `tokio::select!` with a shutdown signal so `prune` runs one
    //     last time on exit and the task exits structurally, rather than
    //     being `.abort()`ed (which can interrupt mid-prune).
    //   - Emit a metric: `reaper_removed_keys`.
    let reaper = tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(60));
        loop { tick.tick().await; limiter.prune(); }
    });

    // ── Serve ──────────────────────────────────────────────────────
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("listening on http://0.0.0.0:3000  (db: ./app.db)");

    // SIMPLE: `with_graceful_shutdown` waits for in-flight requests to finish
    // before exiting. Ctrl-C triggers it.
    //
    // PROD:
    //   - Handle SIGTERM too (k8s sends SIGTERM, not SIGINT).
    //   - Add a shutdown timeout (e.g. 30s) so hung requests don't block deploy.
    //   - Put an outer `tracing::info!("shutting down")` for log visibility.
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            tokio::signal::ctrl_c().await.ok();
        })
        .await
        .unwrap();

    // SIMPLE: belt-and-braces cleanup. In practice `axum::serve` returns only
    // after graceful shutdown, so this runs on the way out.
    reaper.abort();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pool over `sqlite::memory:` with the real schema applied.
    ///
    /// why: `max_connections(1)` is load-bearing. An in-memory SQLite database
    /// lives inside its connection -- a second pooled connection would open a
    /// *different*, empty database, and the tables would appear to vanish
    /// halfway through a test. This is the classic in-memory-SQLite trap.
    async fn memory_db() -> SqlitePool {
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("open in-memory sqlite");
        init_db(&db).await.expect("schema");
        db
    }

    fn state(db: SqlitePool) -> AppState {
        AppState {
            jwt_secret: Arc::new("test-secret".into()),
            db,
            limiter: Arc::new(SlidingWindowLimiter::new(100, Duration::from_secs(60))),
        }
    }

    #[tokio::test]
    async fn schema_setup_is_idempotent() {
        let db = memory_db().await;
        init_db(&db).await.expect("second run must not fail");

        let users: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
            .fetch_one(&db)
            .await
            .expect("count users");
        assert_eq!(users, 1, "`INSERT OR IGNORE` must not duplicate the seed");
    }

    #[tokio::test]
    async fn login_mints_a_token_only_for_known_credentials() {
        let app = state(memory_db().await);

        let response = login(
            State(app.clone()),
            Json(LoginRequest {
                username: "alice".into(),
                password: "secret".into(),
            }),
        )
        .await
        .expect("the seeded credentials are valid");

        // The token must be a real JWT for alice, not merely non-empty: decode it
        // with the same secret the handler signed it with.
        let decoded = decode::<Claims>(
            &response.token,
            &DecodingKey::from_secret(b"test-secret"),
            &Validation::default(),
        )
        .expect("token verifies");
        assert_eq!(decoded.claims.sub, "alice");
        assert_eq!(decoded.claims.token_type, "access");

        let wrong_password = login(
            State(app.clone()),
            Json(LoginRequest {
                username: "alice".into(),
                password: "guess".into(),
            }),
        )
        .await;
        assert!(matches!(wrong_password, Err(AppError::InvalidCredentials)));

        let unknown_user = login(
            State(app),
            Json(LoginRequest {
                username: "mallory".into(),
                password: "secret".into(),
            }),
        )
        .await;
        assert!(matches!(unknown_user, Err(AppError::InvalidCredentials)));
    }

    #[tokio::test]
    async fn create_note_stores_the_signed_author_and_list_notes_reads_it_back() {
        let app = state(memory_db().await);

        let created = create_note(
            State(app.clone()),
            Claims::new("alice".into(), ChronoDuration::hours(1)),
            Json(NewNote {
                content: "first note".into(),
            }),
        )
        .await
        .expect("insert");
        assert!(created.id > 0, "`RETURNING id` must give the new row id");
        assert_eq!(created.author, "alice");

        let listed = list_notes(State(app)).await.expect("select").0;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].content, "first note");
        assert_eq!(listed[0].author, "alice");
    }

    #[tokio::test]
    async fn a_missing_table_surfaces_as_a_generic_database_error() {
        let db = memory_db().await;
        sqlx::query("DROP TABLE notes")
            .execute(&db)
            .await
            .expect("drop");

        let result = create_note(
            State(state(db)),
            Claims::new("alice".into(), ChronoDuration::hours(1)),
            Json(NewNote {
                content: "lost".into(),
            }),
        )
        .await;

        // The handler must not leak the SQL error to the client -- only `Db`,
        // which maps to a generic 500.
        assert!(matches!(result, Err(AppError::Db)));
    }
}
