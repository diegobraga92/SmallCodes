//! A SQLite-free Axum JSON CRUD endpoint over an injectable `Repository` trait.
//! Handlers stay thin; validation and status codes are the contract.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

/// A stored item with a server-assigned id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: i64,
    pub name: String,
}

/// Request body for creating an item.
#[derive(Debug, Deserialize)]
pub struct NewItem {
    pub name: String,
}

/// Error from the storage layer.
#[derive(Debug)]
pub struct RepoError(pub String);

impl std::fmt::Display for RepoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "repository error: {}", self.0)
    }
}

impl std::error::Error for RepoError {}

/// Storage seam: handlers depend on this trait, so production can use a database
/// and tests can use the in-memory implementation below.
pub trait Repository: Send + Sync {
    fn create(&self, name: &str) -> Result<Item, RepoError>;
    fn get(&self, id: i64) -> Result<Option<Item>, RepoError>;
    fn list(&self) -> Result<Vec<Item>, RepoError>;
    fn delete(&self, id: i64) -> Result<bool, RepoError>;
}

/// In-memory `Repository`; enough to exercise the whole router without SQL.
#[derive(Clone, Default)]
pub struct MemoryRepo {
    inner: Arc<Mutex<MemoryState>>,
}

#[derive(Default)]
struct MemoryState {
    next_id: i64,
    items: HashMap<i64, Item>,
}

impl MemoryRepo {
    pub fn new() -> Self {
        MemoryRepo::default()
    }
}

impl Repository for MemoryRepo {
    fn create(&self, name: &str) -> Result<Item, RepoError> {
        let mut state = self
            .inner
            .lock()
            .map_err(|_| RepoError("mutex poisoned".to_string()))?;
        let id = state.next_id + 1;
        state.next_id = id;
        let item = Item {
            id,
            name: name.to_string(),
        };
        state.items.insert(id, item.clone());
        Ok(item)
    }

    fn get(&self, id: i64) -> Result<Option<Item>, RepoError> {
        let state = self
            .inner
            .lock()
            .map_err(|_| RepoError("mutex poisoned".to_string()))?;
        Ok(state.items.get(&id).cloned())
    }

    fn list(&self) -> Result<Vec<Item>, RepoError> {
        let state = self
            .inner
            .lock()
            .map_err(|_| RepoError("mutex poisoned".to_string()))?;
        let mut items: Vec<Item> = state.items.values().cloned().collect();
        items.sort_by_key(|item| item.id);
        Ok(items)
    }

    fn delete(&self, id: i64) -> Result<bool, RepoError> {
        let mut state = self
            .inner
            .lock()
            .map_err(|_| RepoError("mutex poisoned".to_string()))?;
        Ok(state.items.remove(&id).is_some())
    }
}

/// Application state shared by all handlers.
#[derive(Clone)]
pub struct AppState {
    pub repo: Arc<dyn Repository>,
}

impl AppState {
    pub fn new(repo: Arc<dyn Repository>) -> Self {
        AppState { repo }
    }
}

/// Build the router.
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/items", get(list_items).post(create_item))
        .route("/items/{id}", get(get_item).delete(delete_item))
        .with_state(state)
}

async fn health() -> &'static str {
    "ok"
}

async fn list_items(State(state): State<AppState>) -> Result<Json<Vec<Item>>, StatusCode> {
    state
        .repo
        .list()
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn create_item(
    State(state): State<AppState>,
    Json(body): Json<NewItem>,
) -> Result<(StatusCode, Json<Item>), StatusCode> {
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let item = state
        .repo
        .create(name)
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
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn delete_item(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    let removed = state
        .repo
        .delete(id)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if removed {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(StatusCode::NOT_FOUND)
    }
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
        let repo: Arc<dyn Repository> = Arc::new(MemoryRepo::new());
        app(AppState::new(repo))
    }

    async fn json_body(response: Response) -> Value {
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    fn get_req(uri: &str) -> Request<Body> {
        Request::builder().uri(uri).body(Body::empty()).unwrap()
    }

    fn post_req(uri: &str, body: &str) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    }

    fn delete_req(uri: &str) -> Request<Body> {
        Request::builder()
            .method("DELETE")
            .uri(uri)
            .body(Body::empty())
            .unwrap()
    }

    #[tokio::test]
    async fn health_is_ok() {
        let response = router().oneshot(get_req("/health")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn full_crud_cycle() {
        let app = router();

        let created = app
            .clone()
            .oneshot(post_req("/items", r#"{"name":"widget"}"#))
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);
        let body = json_body(created).await;
        assert_eq!(body["name"], "widget");
        let id = body["id"].as_i64().unwrap();

        let fetched = app
            .clone()
            .oneshot(get_req(&format!("/items/{id}")))
            .await
            .unwrap();
        assert_eq!(fetched.status(), StatusCode::OK);
        assert_eq!(json_body(fetched).await["name"], "widget");

        let listed = app.clone().oneshot(get_req("/items")).await.unwrap();
        assert_eq!(json_body(listed).await.as_array().unwrap().len(), 1);

        let deleted = app
            .clone()
            .oneshot(delete_req(&format!("/items/{id}")))
            .await
            .unwrap();
        assert_eq!(deleted.status(), StatusCode::NO_CONTENT);

        let missing = app
            .oneshot(get_req(&format!("/items/{id}")))
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn validation_rejects_blank_and_long_names() {
        let app = router();
        let blank = app
            .clone()
            .oneshot(post_req("/items", r#"{"name":"   "}"#))
            .await
            .unwrap();
        assert_eq!(blank.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let long = "x".repeat(101);
        let payload = format!(r#"{{"name":"{long}"}}"#);
        let too_long = app
            .oneshot(post_req("/items", &payload))
            .await
            .unwrap();
        assert_eq!(too_long.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn deleting_or_getting_missing_item_is_not_found() {
        let app = router();
        let deleted = app
            .clone()
            .oneshot(delete_req("/items/999"))
            .await
            .unwrap();
        assert_eq!(deleted.status(), StatusCode::NOT_FOUND);

        let fetched = app.oneshot(get_req("/items/999")).await.unwrap();
        assert_eq!(fetched.status(), StatusCode::NOT_FOUND);
    }
}
