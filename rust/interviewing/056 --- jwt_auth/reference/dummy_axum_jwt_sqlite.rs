//! Single-file Axum + JWT + SQLite demo for a 40-minute interview.
//! Endpoints:
//!   GET  /notes     (unprotected) — list every note
//!   POST /notes     (protected)   — create a note as the logged-in user
//!   POST /login     (public)      — issue a JWT
//!   GET  /whoami    (protected)   — echo the user's sub claim

use std::sync::Arc;

use axum::{
    Json, RequestPartsExt, Router,
    extract::{FromRef, FromRequestParts, State},
    http::{StatusCode, request::Parts},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use axum_extra::{
    TypedHeader,
    headers::{Authorization, authorization::Bearer},
};
use chrono::{Duration, Utc};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
use std::time::Duration as StdDuration; // only if you use the options-builder form

// ────────────────────────── JWT claims ──────────────────────────
/// The JWT payload. `sub` = user id; `exp` is required (auto-validated by
/// jsonwebtoken); `iat` allows clock-skew checks; `token_type` distinguishes
/// access from refresh tokens so a refresh token can't be replayed here.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String,
    pub exp: i64,
    pub iat: i64,
    pub token_type: String,
}

impl Claims {
    fn new(user_id: String, ttl: Duration) -> Self {
        let now = Utc::now();
        Self {
            sub: user_id,
            exp: (now + ttl).timestamp(),
            iat: now.timestamp(),
            token_type: "access".into(),
        }
    }
}

// ────────────────────────── Shared state ─────────────────────────
/// `Arc<String>` makes cloning cheap. In prod, load the secret from env or a
/// secrets manager — never hardcode it. `db` is a pool (clonable, cheap).
#[derive(Clone)]
pub struct AppState {
    pub jwt_secret: Arc<String>,
    pub db: SqlitePool,
}

// ────────────────────────── Auth errors ──────────────────────────
#[derive(Debug)]
pub enum AuthError {
    MissingCredentials,
    InvalidToken,
    TokenCreation,
    Db,
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            AuthError::MissingCredentials => (StatusCode::BAD_REQUEST, "Missing credentials"),
            AuthError::InvalidToken => (StatusCode::UNAUTHORIZED, "Invalid or expired token"),
            AuthError::TokenCreation => {
                (StatusCode::INTERNAL_SERVER_ERROR, "Could not create token")
            }
            AuthError::Db => (StatusCode::INTERNAL_SERVER_ERROR, "Database error"),
        };
        (status, Json(json!({ "error": msg }))).into_response()
    }
}

// ────────────────────────── Claims extractor ─────────────────────
/// Implemented on `FromRequestParts` (not `FromRequest`) so the handler can
/// still read the JSON body afterwards. Any handler that takes
/// `claims: Claims` is automatically protected by this.
impl<S> FromRequestParts<S> for Claims
where
    S: Send + Sync,
    AppState: FromRef<S>,
{
    type Rejection = AuthError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        // Parse `Authorization: Bearer <token>`. TypedHeader enforces RFC 6750.
        let TypedHeader(Authorization(bearer)) = parts
            .extract::<TypedHeader<Authorization<Bearer>>>()
            .await
            .map_err(|_| AuthError::MissingCredentials)?;

        let app = AppState::from_ref(state);
        // Default validation for HS256 already checks `exp`.
        let validation = Validation::default();

        let data = decode::<Claims>(
            bearer.token(),
            &DecodingKey::from_secret(app.jwt_secret.as_bytes()),
            &validation,
        )
        .map_err(|_| AuthError::InvalidToken)?;

        Ok(data.claims)
    }
}

// ────────────────────────── Models ───────────────────────────────
#[derive(Serialize, sqlx::FromRow)]
pub struct Note {
    pub id: i64,
    pub author: String,
    pub content: String,
}

#[derive(Deserialize)]
pub struct NewNote {
    pub content: String,
}

#[derive(Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct LoginResponse {
    pub token: String,
    pub token_type: String,
}

// ────────────────────────── Handlers ─────────────────────────────
/// `POST /login` — look up the user, compare password, sign a JWT.
/// (In prod: store an Argon2 hash and use `argon2::verify_password`.)
pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, AuthError> {
    let row: Option<(String,)> = sqlx::query_as("SELECT password FROM users WHERE username = ?")
        .bind(&payload.username)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| AuthError::Db)?;

    match row {
        Some((pw,)) if pw == payload.password => {
            let claims = Claims::new(payload.username, Duration::hours(1));
            let token = encode(
                &Header::default(), // HS256; use RS256 in multi-service setups
                &claims,
                &EncodingKey::from_secret(state.jwt_secret.as_bytes()),
            )
            .map_err(|_| AuthError::TokenCreation)?;
            Ok(Json(LoginResponse {
                token,
                token_type: "Bearer".into(),
            }))
        }
        _ => Err(AuthError::MissingCredentials),
    }
}

/// **Unprotected**: no `Claims` param, so anyone can call it.
pub async fn list_notes(State(state): State<AppState>) -> Result<Json<Vec<Note>>, AuthError> {
    let notes = sqlx::query_as::<_, Note>("SELECT id, author, content FROM notes ORDER BY id")
        .fetch_all(&state.db)
        .await
        .map_err(|_| AuthError::Db)?;
    Ok(Json(notes))
}

/// **Protected**: the `claims: Claims` param triggers the extractor above.
/// `claims.sub` is trustworthy — it was signed by us and just verified.
pub async fn create_note(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<NewNote>,
) -> Result<Json<Note>, AuthError> {
    // `RETURNING id` avoids a second round-trip (SQLite ≥ 3.35).
    let id: i64 =
        sqlx::query_scalar("INSERT INTO notes (author, content) VALUES (?, ?) RETURNING id")
            .bind(&claims.sub)
            .bind(&payload.content)
            .fetch_one(&state.db)
            .await
            .map_err(|_| AuthError::Db)?;

    Ok(Json(Note {
        id,
        author: claims.sub,
        content: payload.content,
    }))
}

/// **Protected**: the simplest possible authenticated handler.
pub async fn whoami(claims: Claims) -> String {
    format!("Hello, {}!", claims.sub)
}

// ────────────────────────── main ─────────────────────────────────
#[tokio::main]
async fn main() {
    // ── File-backed SQLite with WAL ──────────────────────────────
    //
    // `mode=rwc`            → read-write, create the file if missing.
    // `_journal_mode=WAL`   → Write-Ahead Logging. This is what makes
    //                         multiple connections *usable*: readers can
    //                         read while a writer writes. Without WAL,
    //                         every write blocks every reader.
    // `_busy_timeout=5000`  → if a connection can't get the write lock
    //                         immediately, wait up to 5s instead of
    //                         instantly returning SQLITE_BUSY.
    let db = SqlitePoolOptions::new()
        // A pool of 5 is more than SQLite can use for writes (only one
        // writer runs at a time), but it gives concurrent readers room.
        // SQLite serialises writes internally via the WAL, so this is
        // safe; the only downside of a very large pool is idle handles.
        .max_connections(5)
        .connect("sqlite://app.db?mode=rwc&_journal_mode=WAL&_busy_timeout=5000")
        .await
        .expect("open sqlite");

    // ── Schema + seed ────────────────────────────────────────────
    // On a file, the DB persists across restarts, so we must use
    // `IF NOT EXISTS` / `OR IGNORE` — otherwise the second `cargo run`
    // fails with "table already exists".
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS users (username TEXT PRIMARY KEY, password TEXT NOT NULL)",
    )
    .execute(&db)
    .await
    .unwrap();

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS notes (\
            id INTEGER PRIMARY KEY AUTOINCREMENT, \
            author TEXT NOT NULL, \
            content TEXT NOT NULL)",
    )
    .execute(&db)
    .await
    .unwrap();

    sqlx::query("INSERT OR IGNORE INTO users (username, password) VALUES ('alice', 'secret')")
        .execute(&db)
        .await
        .unwrap();

    let state = AppState {
        jwt_secret: Arc::new(
            std::env::var("JWT_SECRET").unwrap_or_else(|_| "dev-only-change-me".into()),
        ),
        db,
    };

    let app = Router::new()
        .route("/notes", get(list_notes).post(create_note))
        .route("/login", post(login))
        .route("/whoami", get(whoami))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("listening on http://0.0.0.0:3000  (db: ./app.db)");
    axum::serve(listener, app).await.unwrap();
}
