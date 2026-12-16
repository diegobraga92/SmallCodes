//! JWT authentication middleware and extractor for Axum, with Argon2 password
//! hashing and role-based authorization.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::{FromRequestParts, Request, State};
use axum::http::StatusCode;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Admin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub role: Role,
    pub iat: u64,
    pub exp: u64,
}

#[derive(Debug, Clone)]
pub struct StoredUser {
    pub username: String,
    pub password_hash: String,
    pub role: Role,
}

impl StoredUser {
    pub fn new(
        username: impl Into<String>,
        password: &str,
        role: Role,
    ) -> Result<Self, AuthError> {
        let password_hash = hash_password(password)?;
        Ok(Self {
            username: username.into(),
            password_hash,
            role,
        })
    }
}

#[derive(Clone)]
pub struct AppState {
    pub secret: Arc<String>,
    pub ttl_secs: u64,
    pub users: Arc<HashMap<String, StoredUser>>,
}

impl AppState {
    pub fn new(secret: impl Into<String>, ttl_secs: u64, users: Vec<StoredUser>) -> Self {
        let users = users
            .into_iter()
            .map(|user| (user.username.clone(), user))
            .collect();
        Self {
            secret: Arc::new(secret.into()),
            ttl_secs,
            users: Arc::new(users),
        }
    }
}

#[derive(Debug)]
pub enum AuthError {
    InvalidCredentials,
    MissingToken,
    InvalidToken,
    TokenExpired,
    Forbidden,
    Internal(String),
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthError::InvalidCredentials => write!(f, "invalid username or password"),
            AuthError::MissingToken => write!(f, "missing bearer token"),
            AuthError::InvalidToken => write!(f, "invalid bearer token"),
            AuthError::TokenExpired => write!(f, "bearer token has expired"),
            AuthError::Forbidden => write!(f, "insufficient permissions"),
            AuthError::Internal(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for AuthError {}

impl From<jsonwebtoken::errors::Error> for AuthError {
    fn from(err: jsonwebtoken::errors::Error) -> Self {
        if matches!(err.kind(), ErrorKind::ExpiredSignature) {
            AuthError::TokenExpired
        } else {
            AuthError::InvalidToken
        }
    }
}
pub fn hash_password(password: &str) -> Result<String, AuthError> {
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|err| AuthError::Internal(format!("password hashing failed: {err}")))?;
    Ok(hash.to_string())
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

pub fn issue_token(
    secret: &str,
    subject: &str,
    role: Role,
    ttl_secs: u64,
) -> Result<String, AuthError> {
    issue_token_at(secret, subject, role, now_unix_secs(), ttl_secs)
}

pub fn issue_token_at(
    secret: &str,
    subject: &str,
    role: Role,
    issued_at: u64,
    ttl_secs: u64,
) -> Result<String, AuthError> {
    let claims = Claims {
        sub: subject.to_string(),
        role,
        iat: issued_at,
        exp: issued_at.saturating_add(ttl_secs),
    };
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|err| AuthError::Internal(format!("token encoding failed: {err}")))
}

pub fn verify_token(token: &str, secret: &str) -> Result<Claims, AuthError> {
    let data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::new(Algorithm::HS256),
    )?;
    Ok(data.claims)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthUser {
    pub username: String,
    pub role: Role,
}

impl AuthUser {
    pub fn require_admin(&self) -> Result<(), AuthError> {
        if self.role == Role::Admin {
            Ok(())
        } else {
            Err(AuthError::Forbidden)
        }
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AuthError;

    async fn from_request_parts(
        parts: &mut Parts,
        _state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<AuthUser>()
            .cloned()
            .ok_or(AuthError::MissingToken)
    }
}

#[derive(Debug, Serialize)]
struct AuthErrorBody {
    error: &'static str,
    message: String,
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        let (status, error) = match &self {
            AuthError::InvalidCredentials => (StatusCode::UNAUTHORIZED, "invalid_credentials"),
            AuthError::MissingToken => (StatusCode::UNAUTHORIZED, "missing_token"),
            AuthError::InvalidToken => (StatusCode::UNAUTHORIZED, "invalid_token"),
            AuthError::TokenExpired => (StatusCode::UNAUTHORIZED, "token_expired"),
            AuthError::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            AuthError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal_error"),
        };
        let message = match self {
            AuthError::Internal(_) => "internal server error".to_string(),
            other => other.to_string(),
        };
        (
            status,
            Json(AuthErrorBody {
                error,
                message,
            }),
        )
            .into_response()
    }
}

pub async fn require_auth(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Result<Response, AuthError> {
    let token = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or(AuthError::MissingToken)?;
    let claims = verify_token(token, &state.secret)?;
    request.extensions_mut().insert(AuthUser {
        username: claims.sub,
        role: claims.role,
    });
    Ok(next.run(request).await)
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub token: String,
    pub token_type: &'static str,
}

#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub username: String,
    pub role: Role,
}

async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, AuthError> {
    let username = req.username.trim();
    let user = state
        .users
        .get(username)
        .ok_or(AuthError::InvalidCredentials)?;
    if !verify_password(&req.password, &user.password_hash) {
        return Err(AuthError::InvalidCredentials);
    }
    let token = issue_token(&state.secret, &user.username, user.role, state.ttl_secs)?;
    Ok(Json(LoginResponse {
        token,
        token_type: "Bearer",
    }))
}

async fn me(user: AuthUser) -> Json<MeResponse> {
    Json(MeResponse {
        username: user.username,
        role: user.role,
    })
}

async fn admin(user: AuthUser) -> Result<Json<MeResponse>, AuthError> {
    user.require_admin()?;
    Ok(Json(MeResponse {
        username: user.username,
        role: user.role,
    }))
}

pub fn app(state: AppState) -> Router {
    let protected = Router::new()
        .route("/me", get(me))
        .route("/admin", get(admin))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_auth));
    Router::new()
        .route("/login", post(login))
        .merge(protected)
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use axum::response::Response;
    use serde_json::Value;
    use tower::ServiceExt;

    fn state() -> AppState {
        let admin = StoredUser::new("admin", "admin-pass", Role::Admin).unwrap();
        let alice = StoredUser::new("alice", "alice-pass", Role::User).unwrap();
        AppState::new("test-secret", 3600, vec![admin, alice])
    }

    fn login_req(username: &str, password: &str) -> Request<Body> {
        let body = serde_json::json!({"username": username, "password": password}).to_string();
        Request::builder()
            .method("POST")
            .uri("/login")
            .header("content-type", "application/json")
            .body(Body::from(body))
            .unwrap()
    }

    fn get_req(uri: &str, token: Option<&str>) -> Request<Body> {
        let mut builder = Request::builder().uri(uri);
        if let Some(token) = token {
            builder = builder.header("authorization", format!("Bearer {token}"));
        }
        builder.body(Body::empty()).unwrap()
    }

    async fn json_body(response: Response) -> Value {
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    async fn token_for(app: &Router, username: &str, password: &str) -> String {
        let response = app
            .clone()
            .oneshot(login_req(username, password))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        json_body(response).await["token"]
            .as_str()
            .unwrap()
            .to_string()
    }

    #[tokio::test]
    async fn password_hashes_are_salted_and_verified() {
        let first = hash_password("secret").unwrap();
        let second = hash_password("secret").unwrap();
        assert_ne!(first, second);
        assert!(verify_password("secret", &first));
        assert!(verify_password("secret", &second));
        assert!(!verify_password("wrong", &first));
    }

    #[tokio::test]
    async fn login_and_me_round_trip() {
        let app = app(state());
        let response = app
            .clone()
            .oneshot(login_req("alice", "alice-pass"))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        assert_eq!(body["token_type"], "Bearer");
        let token = body["token"].as_str().unwrap();

        let me = app
            .clone()
            .oneshot(get_req("/me", Some(token)))
            .await
            .unwrap();
        assert_eq!(me.status(), StatusCode::OK);
        let body = json_body(me).await;
        assert_eq!(body["username"], "alice");
        assert_eq!(body["role"], "user");

        let missing = app.clone().oneshot(get_req("/me", None)).await.unwrap();
        assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(json_body(missing).await["error"], "missing_token");

        let invalid = app
            .oneshot(get_req("/me", Some("not-a-jwt")))
            .await
            .unwrap();
        assert_eq!(invalid.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(json_body(invalid).await["error"], "invalid_token");
    }

    #[tokio::test]
    async fn bad_credentials_do_not_reveal_user_existence() {
        let app = app(state());
        let wrong = app
            .clone()
            .oneshot(login_req("alice", "nope"))
            .await
            .unwrap();
        let unknown = app
            .clone()
            .oneshot(login_req("nobody", "nope"))
            .await
            .unwrap();
        assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(unknown.status(), StatusCode::UNAUTHORIZED);
        let wrong_body = json_body(wrong).await;
        let unknown_body = json_body(unknown).await;
        assert_eq!(wrong_body["error"], "invalid_credentials");
        assert_eq!(unknown_body["error"], "invalid_credentials");
        assert_eq!(wrong_body["message"], unknown_body["message"]);
    }

    #[tokio::test]
    async fn admin_route_requires_admin_role() {
        let app = app(state());
        let alice_token = token_for(&app, "alice", "alice-pass").await;
        let forbidden = app
            .clone()
            .oneshot(get_req("/admin", Some(&alice_token)))
            .await
            .unwrap();
        assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);
        assert_eq!(json_body(forbidden).await["error"], "forbidden");

        let admin_token = token_for(&app, "admin", "admin-pass").await;
        let allowed = app
            .oneshot(get_req("/admin", Some(&admin_token)))
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        assert_eq!(json_body(allowed).await["role"], "admin");
    }

    #[tokio::test]
    async fn expired_and_wrong_secret_tokens_are_rejected() {
        let app = app(state());
        let expired = issue_token_at("test-secret", "alice", Role::User, 0, 1).unwrap();
        let response = app
            .clone()
            .oneshot(get_req("/me", Some(&expired)))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(json_body(response).await["error"], "token_expired");

        let wrong_secret = issue_token("other-secret", "alice", Role::User, 3600).unwrap();
        let response = app
            .oneshot(get_req("/me", Some(&wrong_secret)))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(json_body(response).await["error"], "invalid_token");
    }
}




