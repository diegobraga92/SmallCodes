//! Typed domain errors, validation and consistent JSON error responses for a
//! small Axum user API.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct User {
    pub id: u32,
    pub username: String,
    pub age: u32,
}

#[derive(Debug, Deserialize)]
pub struct CreateUserRequest {
    pub username: String,
    pub age: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    EmptyUsername,
    UsernameTooShort { min: usize, actual: usize },
    UsernameTooLong { max: usize, actual: usize },
    InvalidUsernameCharacter(char),
    AgeOutOfRange { min: u32, max: u32, actual: u32 },
}

impl ValidationError {
    pub fn field(&self) -> &'static str {
        match self {
            ValidationError::EmptyUsername
            | ValidationError::UsernameTooShort { .. }
            | ValidationError::UsernameTooLong { .. }
            | ValidationError::InvalidUsernameCharacter(_) => "username",
            ValidationError::AgeOutOfRange { .. } => "age",
        }
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValidationError::EmptyUsername => write!(f, "username must not be empty"),
            ValidationError::UsernameTooShort { min, actual } => {
                write!(f, "username must be at least {min} characters, got {actual}")
            }
            ValidationError::UsernameTooLong { max, actual } => {
                write!(f, "username must be at most {max} characters, got {actual}")
            }
            ValidationError::InvalidUsernameCharacter(ch) => {
                write!(f, "username contains invalid character '{ch}'")
            }
            ValidationError::AgeOutOfRange { min, max, actual } => {
                write!(f, "age must be between {min} and {max}, got {actual}")
            }
        }
    }
}

impl std::error::Error for ValidationError {}

pub fn validate_username(raw: &str) -> Result<String, ValidationError> {
    let username = raw.trim();
    if username.is_empty() {
        return Err(ValidationError::EmptyUsername);
    }
    let len = username.chars().count();
    if len < 3 {
        return Err(ValidationError::UsernameTooShort { min: 3, actual: len });
    }
    if len > 32 {
        return Err(ValidationError::UsernameTooLong { max: 32, actual: len });
    }
    if let Some(ch) = username
        .chars()
        .find(|ch| !(ch.is_ascii_alphanumeric() || *ch == '_'))
    {
        return Err(ValidationError::InvalidUsernameCharacter(ch));
    }
    Ok(username.to_string())
}

pub fn validate_age(age: u32) -> Result<(), ValidationError> {
    if (13..=120).contains(&age) {
        Ok(())
    } else {
        Err(ValidationError::AgeOutOfRange {
            min: 13,
            max: 120,
            actual: age,
        })
    }
}
#[derive(Debug)]
pub enum DomainError {
    Validation(ValidationError),
    Conflict(String),
    NotFound(String),
    Internal(String),
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DomainError::Validation(err) => write!(f, "{err}"),
            DomainError::Conflict(message) => write!(f, "{message}"),
            DomainError::NotFound(message) => write!(f, "{message}"),
            DomainError::Internal(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for DomainError {}

impl From<ValidationError> for DomainError {
    fn from(err: ValidationError) -> Self {
        DomainError::Validation(err)
    }
}

#[derive(Debug)]
pub enum ApiError {
    BadRequest(String),
    Validation(ValidationError),
    Conflict(String),
    NotFound(String),
    Internal(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::BadRequest(message) => write!(f, "{message}"),
            ApiError::Validation(err) => write!(f, "{err}"),
            ApiError::Conflict(message) => write!(f, "{message}"),
            ApiError::NotFound(message) => write!(f, "{message}"),
            ApiError::Internal(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for ApiError {}

impl From<ValidationError> for ApiError {
    fn from(err: ValidationError) -> Self {
        ApiError::Validation(err)
    }
}

impl From<DomainError> for ApiError {
    fn from(err: DomainError) -> Self {
        match err {
            DomainError::Validation(err) => ApiError::Validation(err),
            DomainError::Conflict(message) => ApiError::Conflict(message),
            DomainError::NotFound(message) => ApiError::NotFound(message),
            DomainError::Internal(message) => ApiError::Internal(message),
        }
    }
}

impl From<std::num::ParseIntError> for ApiError {
    fn from(err: std::num::ParseIntError) -> Self {
        ApiError::BadRequest(format!("invalid integer: {err}"))
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(err: serde_json::Error) -> Self {
        ApiError::BadRequest(format!("invalid json: {err}"))
    }
}
#[derive(Debug, Serialize)]
struct ErrorBody {
    error: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    field: Option<&'static str>,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            ApiError::BadRequest(message) => (
                StatusCode::BAD_REQUEST,
                ErrorBody {
                    error: "bad_request",
                    message,
                    field: None,
                },
            ),
            ApiError::Validation(err) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                ErrorBody {
                    error: "validation_failed",
                    field: Some(err.field()),
                    message: err.to_string(),
                },
            ),
            ApiError::Conflict(message) => (
                StatusCode::CONFLICT,
                ErrorBody {
                    error: "conflict",
                    message,
                    field: None,
                },
            ),
            ApiError::NotFound(message) => (
                StatusCode::NOT_FOUND,
                ErrorBody {
                    error: "not_found",
                    message,
                    field: None,
                },
            ),
            ApiError::Internal(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorBody {
                    error: "internal_error",
                    message: "internal server error".to_string(),
                    field: None,
                },
            ),
        };
        (status, Json(body)).into_response()
    }
}

#[derive(Default)]
struct AppStateInner {
    next_id: u32,
    users: HashMap<u32, User>,
}

#[derive(Clone, Default)]
pub struct AppState {
    inner: Arc<Mutex<AppStateInner>>,
}

impl AppState {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, AppStateInner>, ApiError> {
        self.inner
            .lock()
            .map_err(|_| ApiError::Internal("user store poisoned".to_string()))
    }
}

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/users", post(create_user))
        .route("/users/{id}", get(get_user))
        .with_state(state)
}

async fn create_user(
    State(state): State<AppState>,
    Json(req): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<User>), ApiError> {
    let username = validate_username(&req.username)?;
    validate_age(req.age)?;
    let mut inner = state.lock()?;
    if inner
        .users
        .values()
        .any(|user| user.username.eq_ignore_ascii_case(&username))
    {
        return Err(DomainError::Conflict(format!(
            "username '{username}' is already taken"
        ))
        .into());
    }
    inner.next_id += 1;
    let id = inner.next_id;
    let user = User {
        id,
        username,
        age: req.age,
    };
    inner.users.insert(id, user.clone());
    Ok((StatusCode::CREATED, Json(user)))
}

async fn get_user(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<Json<User>, ApiError> {
    let id: u32 = raw_id.parse()?;
    let inner = state.lock()?;
    let user = inner
        .users
        .get(&id)
        .cloned()
        .ok_or_else(|| DomainError::NotFound(format!("user {id} not found")))?;
    Ok(Json(user))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use axum::response::Response;
    use serde_json::Value;
    use tower::ServiceExt;

    fn router() -> Router {
        app(AppState::new())
    }

    fn post_user(body: &str) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri("/users")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    }

    fn get_user_req(uri: &str) -> Request<Body> {
        Request::builder().uri(uri).body(Body::empty()).unwrap()
    }

    async fn json_body(response: Response) -> Value {
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn creates_and_fetches_a_user() {
        let app = router();
        let created = app
            .clone()
            .oneshot(post_user(r#"{"username":"  alice_1  ","age":30}"#))
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);
        let body = json_body(created).await;
        assert_eq!(body["username"], "alice_1");
        assert_eq!(body["age"], 30);
        let id = body["id"].as_u64().unwrap();

        let fetched = app
            .clone()
            .oneshot(get_user_req(&format!("/users/{id}")))
            .await
            .unwrap();
        assert_eq!(fetched.status(), StatusCode::OK);
        assert_eq!(json_body(fetched).await["username"], "alice_1");
    }

    #[tokio::test]
    async fn validation_errors_include_field_and_message() {
        let app = router();
        let short = app
            .clone()
            .oneshot(post_user(r#"{"username":" a ","age":30}"#))
            .await
            .unwrap();
        assert_eq!(short.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = json_body(short).await;
        assert_eq!(body["error"], "validation_failed");
        assert_eq!(body["field"], "username");
        assert!(body["message"].as_str().unwrap().contains("at least 3"));

        let young = app
            .clone()
            .oneshot(post_user(r#"{"username":"bob","age":5}"#))
            .await
            .unwrap();
        assert_eq!(young.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = json_body(young).await;
        assert_eq!(body["error"], "validation_failed");
        assert_eq!(body["field"], "age");

        let bad_char = app
            .clone()
            .oneshot(post_user(r#"{"username":"bad name","age":30}"#))
            .await
            .unwrap();
        assert_eq!(bad_char.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(json_body(bad_char).await["field"], "username");
    }

    #[tokio::test]
    async fn duplicate_username_conflicts_case_insensitively() {
        let app = router();
        let first = app
            .clone()
            .oneshot(post_user(r#"{"username":"alice","age":30}"#))
            .await
            .unwrap();
        assert_eq!(first.status(), StatusCode::CREATED);
        let duplicate = app
            .clone()
            .oneshot(post_user(r#"{"username":"ALICE","age":31}"#))
            .await
            .unwrap();
        assert_eq!(duplicate.status(), StatusCode::CONFLICT);
        let body = json_body(duplicate).await;
        assert_eq!(body["error"], "conflict");
    }

    #[tokio::test]
    async fn malformed_id_is_bad_request_and_missing_user_is_not_found() {
        let app = router();
        let malformed = app
            .clone()
            .oneshot(get_user_req("/users/not-a-number"))
            .await
            .unwrap();
        assert_eq!(malformed.status(), StatusCode::BAD_REQUEST);
        let body = json_body(malformed).await;
        assert_eq!(body["error"], "bad_request");
        assert!(body.get("field").is_none());

        let missing = app
            .clone()
            .oneshot(get_user_req("/users/999"))
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        let body = json_body(missing).await;
        assert_eq!(body["error"], "not_found");
    }

    #[tokio::test]
    async fn internal_errors_do_not_leak_details() {
        let response = ApiError::Internal("db password leaked".into()).into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body = json_body(response).await;
        assert_eq!(body["error"], "internal_error");
        assert_eq!(body["message"], "internal server error");
        assert!(!body.to_string().contains("password"));
    }
}



