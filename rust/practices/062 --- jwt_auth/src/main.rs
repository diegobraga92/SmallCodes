//! JWT authentication for an Axum service: mint an HS256 token, verify it in an
//! extractor, and protect a route with it.
//!
//! The original crate was named `axum_jwt` and contained no JWT at all: it served an
//! unauthenticated `/notes` list, created its table with a non-idempotent `CREATE
//! TABLE`, and `.unwrap()`ed every database call. This is the token layer the name
//! promises.
//!
//! Three decisions carry it:
//!
//! * **Verification lives in an extractor**, so a handler taking `claims: Claims`
//!   cannot forget to authenticate, and the body stays available because the trait is
//!   `FromRequestParts`, not `FromRequest`.
//! * **`exp` is checked by the library**, not by hand: `Validation::new(HS256)` rejects
//!   expired tokens and tokens signed with another key. A hand-rolled check forgets
//!   `nbf`, or the algorithm, or the signature.
//! * **The credential check is deliberately absent.** Minting for a subject without a
//!   password would enshrine a fake login; the password flow (hashing, comparison,
//!   issuance) is item `057`.
//!
//! HS256 with one shared secret is what a single service uses. A multi-service system
//! needs RS256 plus a key id so verifiers do not hold the signing key -- the first
//! follow-up in the README.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRef, FromRequestParts, State},
    http::{StatusCode, header::AUTHORIZATION, request::Parts},
    response::{IntoResponse, Response},
    routing::get,
};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use sqlx::{SqlitePool, prelude::FromRow, sqlite::SqlitePoolOptions};

/// Lifetime of a minted token, in seconds.
const ACCESS_TTL_SECS: i64 = 3_600;

/// Shared state: one database pool, one signing secret.
#[derive(Clone)]
struct AppState {
    db: SqlitePool,
    secret: Arc<String>,
}

/// One row of the notes table.
#[derive(Serialize, FromRow, Debug, PartialEq)]
struct Note {
    id: i64,
    author: String,
    content: String,
}

/// The claims carried by an access token. `exp` and `iat` are Unix seconds.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct Claims {
    /// Subject: who the token is about. Here, the username.
    sub: String,
    /// Expiry. Mandatory for safety, and enforced by `Validation`.
    exp: usize,
    /// Issued-at, so a verifier can reject a token "from the future" and an
    /// operator can invalidate everything issued before an incident.
    iat: usize,
}

/// Why a request was not authenticated.
#[derive(Debug, PartialEq, Eq)]
enum AuthError {
    MissingToken,
    InvalidToken,
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        // why: one message for "bad signature", "wrong algorithm" and "expired".
        // Telling a client *which* is a small oracle for an attacker, and none of
        // them is actionable for a legitimate caller.
        let message = match self {
            Self::MissingToken => "missing Authorization header",
            Self::InvalidToken => "invalid or expired token",
        };
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": message })),
        )
            .into_response()
    }
}

impl<S> FromRequestParts<S> for Claims
where
    S: Send + Sync,
    AppState: FromRef<S>,
{
    type Rejection = AuthError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or(AuthError::MissingToken)?;

        // why: a manual `strip_prefix` rather than a typed header. It keeps the item
        // dependency-light and makes the RFC 6750 shape ("Bearer <token>") explicit;
        // for anything beyond a demo, `axum-extra`'s `TypedHeader<Authorization<Bearer>>`
        // handles the case-insensitivity and stray whitespace this does not.
        let token = header
            .strip_prefix("Bearer ")
            .ok_or(AuthError::InvalidToken)?;

        let app = AppState::from_ref(state);
        verify(&app.secret, token).map_err(|_| AuthError::InvalidToken)
    }
}

/// Signs a token for `subject`, valid from `now` for [`ACCESS_TTL_SECS`].
fn mint(secret: &str, subject: &str, now: i64) -> Result<String, jsonwebtoken::errors::Error> {
    let claims = Claims {
        sub: subject.to_owned(),
        iat: now as usize,
        exp: (now + ACCESS_TTL_SECS) as usize,
    };
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
}

/// Verifies a token and returns its claims.
fn verify(secret: &str, token: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
    let validation = Validation::new(Algorithm::HS256);
    Ok(decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )?
    .claims)
}

/// Creates the table if it does not exist. Idempotent, so `main` and the tests can
/// both call it -- and so a second run against a persisted database does not fail,
/// which the original's bare `CREATE TABLE` did.
async fn init_db(db: &SqlitePool) -> sqlx::Result<()> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS notes (\
            id INTEGER PRIMARY KEY AUTOINCREMENT, \
            author TEXT NOT NULL, \
            content TEXT NOT NULL)",
    )
    .execute(db)
    .await?;
    Ok(())
}

/// `GET /notes` -- protected; returns only the caller's own notes, oldest first.
async fn list_notes(
    State(state): State<AppState>,
    claims: Claims,
) -> Result<Json<Vec<Note>>, StatusCode> {
    let notes = sqlx::query_as::<_, Note>(
        "SELECT id, author, content FROM notes WHERE author = ? ORDER BY id",
    )
    .bind(&claims.sub)
    .fetch_all(&state.db)
    .await
    // why: the SQL error is mapped to a status, not forwarded. A 500 carrying the
    // database's own message leaks schema details to the client.
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(notes))
}

fn app(state: AppState) -> Router {
    Router::new().route("/notes", get(list_notes)).with_state(state)
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock is after 1970")
        .as_secs() as i64
}

#[tokio::main]
async fn main() {
    // why: an env var with a fallback is a footgun in production -- a deployment that
    // forgets it accepts forged tokens. Fail-fast is the follow-up; the demo warns
    // loudly so the fallback cannot be missed.
    let secret = std::env::var("JWT_SECRET").unwrap_or_else(|_| {
        eprintln!("warning: JWT_SECRET is not set, using the development secret");
        "dev-only-change-me".to_owned()
    });

    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("open in-memory sqlite");
    init_db(&db).await.expect("schema");

    let state = AppState {
        db,
        secret: Arc::new(secret),
    };

    let token = mint(&state.secret, "alice", now_unix()).expect("mint a token");
    println!("token for alice:\n  {token}");
    println!("\nthen: curl -H 'Authorization: Bearer {token}' localhost:3000/notes");

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .expect("bind 3000");
    axum::serve(listener, app(state)).await.expect("serve");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request;

    const SECRET: &str = "test-secret";

    /// A state with a lazy pool: the extractor tests never touch the database.
    fn state_without_db() -> AppState {
        AppState {
            db: SqlitePool::connect_lazy("sqlite::memory:").expect("lazy pool"),
            secret: Arc::new(SECRET.to_owned()),
        }
    }

    async fn memory_db() -> SqlitePool {
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("open in-memory sqlite");
        init_db(&db).await.expect("schema");
        db
    }

    fn parts_with(authorization: Option<&str>) -> Parts {
        let mut builder = Request::builder().uri("/notes");
        if let Some(value) = authorization {
            builder = builder.header(AUTHORIZATION, value);
        }
        builder.body(()).expect("request").into_parts().0
    }

    #[tokio::test]
    async fn a_minted_token_verifies_and_carries_its_claims() {
        let now = now_unix();
        let token = mint(SECRET, "alice", now).expect("mint");
        let claims = verify(SECRET, &token).expect("verify");

        assert_eq!(claims.sub, "alice");
        assert_eq!(claims.iat, now as usize);
        assert_eq!(claims.exp, now as usize + ACCESS_TTL_SECS as usize);
    }

    #[tokio::test]
    async fn a_token_signed_with_another_secret_is_rejected() {
        let token = mint("some-other-secret", "alice", now_unix()).expect("mint");
        assert!(verify(SECRET, &token).is_err());
    }

    #[tokio::test]
    async fn an_expired_token_is_rejected() {
        // `Validation` allows 60 s of leeway by default (clock skew), so "expired"
        // has to be more than a minute in the past to be unambiguous.
        let issued = now_unix() - ACCESS_TTL_SECS - 120;
        let token = mint(SECRET, "alice", issued).expect("mint");
        assert!(verify(SECRET, &token).is_err());
    }

    #[tokio::test]
    async fn the_extractor_rejects_a_missing_header() {
        let state = state_without_db();
        let mut parts = parts_with(None);

        assert_eq!(
            Claims::from_request_parts(&mut parts, &state)
                .await
                .expect_err("no header"),
            AuthError::MissingToken
        );
    }

    #[tokio::test]
    async fn the_extractor_requires_the_bearer_prefix() {
        let state = state_without_db();
        let token = mint(SECRET, "alice", now_unix()).expect("mint");
        let mut parts = parts_with(Some(&token));

        assert_eq!(
            Claims::from_request_parts(&mut parts, &state)
                .await
                .expect_err("no scheme"),
            AuthError::InvalidToken
        );
    }

    #[tokio::test]
    async fn the_extractor_accepts_a_valid_bearer_token() {
        let state = state_without_db();
        let token = mint(SECRET, "alice", now_unix()).expect("mint");
        let mut parts = parts_with(Some(&format!("Bearer {token}")));

        let claims = Claims::from_request_parts(&mut parts, &state)
            .await
            .expect("valid token");
        assert_eq!(claims.sub, "alice");
    }

    #[tokio::test]
    async fn schema_setup_is_idempotent() {
        let db = memory_db().await;
        init_db(&db).await.expect("a second run must not fail");
    }

    #[tokio::test]
    async fn list_notes_returns_only_the_callers_notes_in_order() {
        let db = memory_db().await;
        for (author, content) in [("alice", "a1"), ("bob", "b1"), ("alice", "a2")] {
            sqlx::query("INSERT INTO notes (author, content) VALUES (?, ?)")
                .bind(author)
                .bind(content)
                .execute(&db)
                .await
                .expect("insert");
        }

        let state = AppState {
            db,
            secret: Arc::new(SECRET.to_owned()),
        };
        let claims = Claims {
            sub: "alice".to_owned(),
            exp: 0,
            iat: 0,
        };

        let notes = list_notes(State(state), claims).await.expect("query").0;

        assert_eq!(
            notes
                .iter()
                .map(|note| note.content.as_str())
                .collect::<Vec<_>>(),
            vec!["a1", "a2"],
            "bob's note must not leak, and order is by id"
        );
        assert!(notes.iter().all(|note| note.author == "alice"));
    }
}

