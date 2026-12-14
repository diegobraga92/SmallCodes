//! A small HTTP JSON service in Axum backed by SQLite (through `sqlx`), with JWT
//! auth, a `Repository` trait for dependency injection, auth middleware, and
//! request validation.
//!
//! Run it with `cargo run`: it listens on <http://127.0.0.1:3000> and keeps items
//! in a single-connection in-memory SQLite database. Set `JWT_SECRET` to override
//! the development signing key. The tests drive the whole router through
//! `tower`'s `oneshot` — no sockets, no ports, no flakiness.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use axum::extract::{Path, Request, State};
use axum::http::header::AUTHORIZATION;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::{SqlitePool, SqlitePoolOptions, SqliteRow};
use sqlx::Row;

/// A stored item with a server-assigned id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: i64,
    pub name: String,
}

/// The request body for creating an item.
#[derive(Debug, Deserialize)]
pub struct NewItem {
    pub name: String,
}

/// Login request body.
#[derive(Debug, Deserialize)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

/// Login response carrying a signed token.
#[derive(Debug, Serialize)]
pub struct TokenResponse {
    pub token: String,
}

/// An error from the storage layer.
#[derive(Debug)]
pub struct RepoError(pub sqlx::Error);

impl std::fmt::Display for RepoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "repository error: {}", self.0)
    }
}

impl std::error::Error for RepoError {}

impl From<sqlx::Error> for RepoError {
    fn from(error: sqlx::Error) -> Self {
        RepoError(error)
    }
}

/// Boxed future alias so async methods stay object-safe for `dyn Repository`.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The storage seam. Handlers depend on this trait, so the backend can be
/// swapped (SQLite in production, an in-memory fake in tests).
pub trait Repository: Send + Sync {
    fn create<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Result<Item, RepoError>>;
    fn get<'a>(&'a self, id: i64) -> BoxFuture<'a, Result<Option<Item>, RepoError>>;
    fn list<'a>(&'a self) -> BoxFuture<'a, Result<Vec<Item>, RepoError>>;
    fn delete<'a>(&'a self, id: i64) -> BoxFuture<'a, Result<bool, RepoError>>;
}

/// A SQLite-backed [`Repository`].
#[derive(Clone)]
pub struct SqliteRepo {
    pool: SqlitePool,
}

impl SqliteRepo {
    /// Open a single-connection in-memory database and create the schema. One
    /// connection keeps the `:memory:` database shared across all queries.
    pub async fn connect_in_memory() -> Result<Self, sqlx::Error> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS items (\
             id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL)",
        )
        .execute(&pool)
        .await?;
        Ok(SqliteRepo { pool })
    }
}

fn row_to_item(row: &SqliteRow) -> Item {
    Item {
        id: row.get::<i64, _>("id"),
        name: row.get::<String, _>("name"),
    }
}

impl Repository for SqliteRepo {
    fn create<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Result<Item, RepoError>> {
        Box::pin(async move {
            let result = sqlx::query("INSERT INTO items (name) VALUES (?)")
                .bind(name)
                .execute(&self.pool)
                .await?;
            Ok(Item {
                id: result.last_insert_rowid(),
                name: name.to_string(),
            })
        })
    }

    fn get<'a>(&'a self, id: i64) -> BoxFuture<'a, Result<Option<Item>, RepoError>> {
        Box::pin(async move {
            let row = sqlx::query("SELECT id, name FROM items WHERE id = ?")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
            Ok(row.as_ref().map(row_to_item))
        })
    }

    fn list<'a>(&'a self) -> BoxFuture<'a, Result<Vec<Item>, RepoError>> {
        Box::pin(async move {
            let rows = sqlx::query("SELECT id, name FROM items ORDER BY id")
                .fetch_all(&self.pool)
                .await?;
            Ok(rows.iter().map(row_to_item).collect())
        })
    }

    fn delete<'a>(&'a self, id: i64) -> BoxFuture<'a, Result<bool, RepoError>> {
        Box::pin(async move {
            let result = sqlx::query("DELETE FROM items WHERE id = ?")
                .bind(id)
                .execute(&self.pool)
                .await?;
            Ok(result.rows_affected() > 0)
        })
    }
}

/// Claims embedded in a signed token.
#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
}

/// Issues and verifies HS256 tokens.
#[derive(Clone)]
pub struct JwtConfig {
    secret: String,
}

impl JwtConfig {
    pub fn new(secret: &str) -> Self {
        JwtConfig {
            secret: secret.to_string(),
        }
    }

    /// Issue a token for `subject`, valid until a far-future expiry.
    pub fn issue(&self, subject: &str) -> Result<String, jsonwebtoken::errors::Error> {
        let claims = Claims {
            sub: subject.to_string(),
            exp: 9_999_999_999,
        };
        encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &EncodingKey::from_secret(self.secret.as_bytes()),
        )
    }

    /// Verify a token, returning its claims on success.
    pub fn verify(&self, token: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
        let data = decode::<Claims>(
            token,
            &DecodingKey::from_secret(self.secret.as_bytes()),
            &Validation::new(Algorithm::HS256),
        )?;
        Ok(data.claims)
    }
}

/// Shared application state: the repository (via the trait object) and the JWT
/// configuration.
#[derive(Clone)]
pub struct AppState {
    pub repo: Arc<dyn Repository>,
    pub jwt: JwtConfig,
}

impl AppState {
    pub fn new(repo: Arc<dyn Repository>, jwt: JwtConfig) -> Self {
        AppState { repo, jwt }
    }
}

/// Build the router with public and JWT-protected routes.
pub fn app(state: AppState) -> Router {
    let protected = Router::new()
        .route("/items", get(list_items).post(create_item))
        .route("/items/{id}", get(get_item).delete(delete_item))
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            auth_middleware,
        ));

    Router::new()
        .route("/health", get(health))
        .route("/login", post(login))
        .merge(protected)
        .with_state(state)
}

async fn health() -> &'static str {
    "ok"
}

async fn auth_middleware(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let authorized = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(|token| state.jwt.verify(token).is_ok())
        .unwrap_or(false);
    if authorized {
        Ok(next.run(request).await)
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}

async fn login(
    State(state): State<AppState>,
    Json(creds): Json<Credentials>,
) -> Result<Json<TokenResponse>, StatusCode> {
    if creds.username == "admin" && creds.password == "secret" {
        let token = state
            .jwt
            .issue(&creds.username)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        Ok(Json(TokenResponse { token }))
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}

async fn list_items(State(state): State<AppState>) -> Result<Json<Vec<Item>>, StatusCode> {
    let items = state
        .repo
        .list()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(items))
}

async fn create_item(
    State(state): State<AppState>,
    Json(body): Json<NewItem>,
) -> Result<(StatusCode, Json<Item>), StatusCode> {
    let name = body.name.trim();
    if name.is_empty() || name.len() > 100 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let item = state
        .repo
        .create(name)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok((StatusCode::CREATED, Json(item)))
}

async fn get_item(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Item>, StatusCode> {
    state
        .repo
        .get(id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn delete_item(State(state): State<AppState>, Path(id): Path<i64>) -> Result<StatusCode, StatusCode> {
    let removed = state
        .repo
        .delete(id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if removed {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(StatusCode::NOT_FOUND)
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let secret = std::env::var("JWT_SECRET").unwrap_or_else(|_| "dev-secret".to_string());
    let repo: Arc<dyn Repository> = Arc::new(SqliteRepo::connect_in_memory().await?);
    let router = app(AppState::new(repo, JwtConfig::new(&secret)));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    println!("listening on http://{}", listener.local_addr()?);
    println!("login: POST /login with {{\"username\":\"admin\",\"password\":\"secret\"}}");

    axum::serve(listener, router).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{to_bytes, Body};
    use axum::http::{Request, StatusCode};
    use axum::response::Response;
    use serde_json::Value;
    use tower::ServiceExt; // brings `.oneshot` into scope

    /// Fresh router over its own in-memory SQLite database, plus a valid token.
    async fn router_and_token() -> (axum::Router, String) {
        let repo = SqliteRepo::connect_in_memory().await.unwrap();
        let repo: Arc<dyn Repository> = Arc::new(repo);
        let jwt = JwtConfig::new("test-secret");
        let token = jwt.issue("tester").unwrap();
        (app(AppState::new(repo, jwt)), token)
    }

    async fn json_body(response: Response) -> Value {
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    fn get_req(uri: &str, token: Option<&str>) -> Request<Body> {
        let mut builder = Request::builder().uri(uri);
        if let Some(token) = token {
            builder = builder.header("authorization", format!("Bearer {token}"));
        }
        builder.body(Body::empty()).unwrap()
    }

    fn post_req(uri: &str, body: &str, token: Option<&str>) -> Request<Body> {
        let mut builder = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json");
        if let Some(token) = token {
            builder = builder.header("authorization", format!("Bearer {token}"));
        }
        builder.body(Body::from(body.to_string())).unwrap()
    }

    fn delete_req(uri: &str, token: Option<&str>) -> Request<Body> {
        let mut builder = Request::builder().method("DELETE").uri(uri);
        if let Some(token) = token {
            builder = builder.header("authorization", format!("Bearer {token}"));
        }
        builder.body(Body::empty()).unwrap()
    }

    #[tokio::test]
    async fn health_is_public() {
        let (router, _token) = router_and_token().await;
        let response = router.oneshot(get_req("/health", None)).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn protected_routes_require_a_token() {
        let (router, _token) = router_and_token().await;
        let missing = router.oneshot(get_req("/items", None)).await.unwrap();
        assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);

        let (router, _token) = router_and_token().await;
        let bad = router
            .oneshot(get_req("/items", Some("garbage")))
            .await
            .unwrap();
        assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn login_issues_a_verified_token() {
        let (router, _token) = router_and_token().await;
        let ok = router
            .clone()
            .oneshot(post_req(
                "/login",
                r#"{"username":"admin","password":"secret"}"#,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(ok.status(), StatusCode::OK);
        let token = json_body(ok).await["token"].as_str().unwrap().to_string();
        assert!(!token.is_empty());

        let authed = router.oneshot(get_req("/items", Some(&token))).await.unwrap();
        assert_eq!(authed.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn login_rejects_bad_credentials() {
        let (router, _token) = router_and_token().await;
        let response = router
            .oneshot(post_req(
                "/login",
                r#"{"username":"admin","password":"nope"}"#,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn full_crud_cycle_over_sqlite() {
        let (router, token) = router_and_token().await;

        let created = router
            .clone()
            .oneshot(post_req("/items", r#"{"name":"widget"}"#, Some(&token)))
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);
        let body = json_body(created).await;
        assert_eq!(body["name"], "widget");
        let id = body["id"].as_i64().unwrap();

        let fetched = router
            .clone()
            .oneshot(get_req(&format!("/items/{id}"), Some(&token)))
            .await
            .unwrap();
        assert_eq!(fetched.status(), StatusCode::OK);
        assert_eq!(json_body(fetched).await["name"], "widget");

        let listed = router
            .clone()
            .oneshot(get_req("/items", Some(&token)))
            .await
            .unwrap();
        assert_eq!(json_body(listed).await.as_array().unwrap().len(), 1);

        let deleted = router
            .clone()
            .oneshot(delete_req(&format!("/items/{id}"), Some(&token)))
            .await
            .unwrap();
        assert_eq!(deleted.status(), StatusCode::NO_CONTENT);

        let missing = router
            .oneshot(get_req(&format!("/items/{id}"), Some(&token)))
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn validation_rejects_blank_and_long_names() {
        let (router, token) = router_and_token().await;
        let blank = router
            .clone()
            .oneshot(post_req("/items", r#"{"name":"   "}"#, Some(&token)))
            .await
            .unwrap();
        assert_eq!(blank.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let long = "x".repeat(101);
        let payload = format!(r#"{{"name":"{long}"}}"#);
        let too_long = router
            .oneshot(post_req("/items", &payload, Some(&token)))
            .await
            .unwrap();
        assert_eq!(too_long.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn deleting_missing_item_is_not_found() {
        let (router, token) = router_and_token().await;
        let response = router
            .oneshot(delete_req("/items/999", Some(&token)))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
