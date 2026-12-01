//! A full CRUD endpoint: `POST`, `GET`, `GET /{id}`, `PUT`, `DELETE`, with validation that
//! reports *every* bad field at once, an error type that maps to status codes in one place,
//! and tests that call the router as a service instead of binding a socket.
//!
//! * **Validation is a function, not an `if` inside each handler.** `CreateItem::validate`
//!   returns every problem it can find, so a client with a blank name *and* a negative price
//!   gets both errors in one 422 instead of two round trips and a guessing game.
//! * **One error type owns the status codes.** `ApiError` implements `IntoResponse`, so the
//!   mapping from "what went wrong" to 404/422/500 lives in exactly one `match`. Scattering
//!   `StatusCode::NOT_FOUND` through handlers is how an endpoint ends up returning 200 with an
//!   error body.
//! * **Ids are assigned by the store, never by the client.** `POST` ignores any client-supplied
//!   id: an endpoint that honours it lets a caller overwrite another resource by guessing.
//! * **`PUT` replaces and reports the difference.** A missing resource is 404 rather than an
//!   upsert, because "create it if absent" is `POST`, and conflating the two is how a typo in a
//!   path silently creates a record.
//! * **`DELETE` is idempotent in effect but honest in status.** The first call is 204, the
//!   second is 404: the resource is gone either way, and a caller that retries gets told
//!   whether *it* removed the resource or whether it was already gone.
//! * **Tests go through the router, not the handlers.** `oneshot` gives a real request/response
//!   cycle -- routing, extractors, status codes, JSON bodies -- with no port to collide with and
//!   no sleep to wait for a server. That is the difference between testing the endpoint and
//!   testing the functions behind it.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// The resource. `id` is assigned by the store and is never taken from a request body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: u64,
    pub name: String,
    pub quantity: u32,
    pub price_cents: u64,
}

/// What a client may send: no id, because the server assigns it.
#[derive(Debug, Clone, Deserialize)]
pub struct CreateItem {
    pub name: String,
    pub quantity: u32,
    pub price_cents: u64,
}

/// One field-level problem, in the shape a form can consume.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldError {
    pub field: &'static str,
    pub message: &'static str,
}

impl CreateItem {
    /// Every problem at once: a client should not need four round trips to learn four rules.
    pub fn validate(&self) -> Vec<FieldError> {
        let mut errors = Vec::new();
        let name = self.name.trim();
        if name.is_empty() {
            errors.push(FieldError {
                field: "name",
                message: "must not be empty",
            });
        } else if name.chars().count() > 64 {
            errors.push(FieldError {
                field: "name",
                message: "must be at most 64 characters",
            });
        }
        if self.quantity == 0 {
            errors.push(FieldError {
                field: "quantity",
                message: "must be at least 1",
            });
        } else if self.quantity > 1_000 {
            errors.push(FieldError {
                field: "quantity",
                message: "must be at most 1000",
            });
        }
        if self.price_cents == 0 {
            errors.push(FieldError {
                field: "price_cents",
                message: "must be greater than zero",
            });
        } else if self.price_cents > 100_000_000 {
            errors.push(FieldError {
                field: "price_cents",
                message: "must be at most 100000000",
            });
        }
        errors
    }

    /// The item to store, with the name normalised (trimmed) once, at the boundary.
    fn into_item(self, id: u64) -> Item {
        Item {
            id,
            name: self.name.trim().to_owned(),
            quantity: self.quantity,
            price_cents: self.price_cents,
        }
    }
}

/// Every failure of the endpoint, and the only place statuses are decided.
#[derive(Debug)]
pub enum ApiError {
    NotFound {
        id: u64,
    },
    Validation(Vec<FieldError>),
    /// A poisoned store: a panic happened while the lock was held. Recovering silently would
    /// hide a bug; a 500 keeps it visible without taking the process down.
    StoreUnavailable,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            Self::NotFound { id } => (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": "not found", "id": id })),
            )
                .into_response(),
            Self::Validation(errors) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({ "error": "validation failed", "errors": errors })),
            )
                .into_response(),
            Self::StoreUnavailable => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "store unavailable" })),
            )
                .into_response(),
        }
    }
}

/// The in-memory store. A `BTreeMap` so `GET /items` is ordered and therefore testable.
#[derive(Debug, Default)]
pub struct Store {
    items: BTreeMap<u64, Item>,
    next_id: u64,
}

impl Store {
    pub fn new() -> Self {
        Self::default()
    }

    fn insert(&mut self, item: CreateItem) -> Item {
        let id = self.next_id + 1;
        self.next_id = id;
        let stored = item.into_item(id);
        self.items.insert(id, stored.clone());
        stored
    }

    fn get(&self, id: u64) -> Option<&Item> {
        self.items.get(&id)
    }

    fn replace(&mut self, id: u64, item: CreateItem) -> Option<Item> {
        let existing = self.items.get_mut(&id)?;
        *existing = item.into_item(id);
        Some(existing.clone())
    }

    fn remove(&mut self, id: u64) -> Option<Item> {
        self.items.remove(&id)
    }

    fn all(&self) -> Vec<Item> {
        self.items.values().cloned().collect()
    }
}

/// The state every handler shares. `Arc<Mutex<_>>` and not `Mutex<Arc<_>>`: the lock is per
/// request and short, and the `Arc` is what the router clones.
#[derive(Debug, Clone, Default)]
pub struct AppState {
    store: Arc<Mutex<Store>>,
}

impl AppState {
    pub fn new() -> Self {
        Self::default()
    }
}

/// The route table, separated from `main` so tests can build the same app.
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/items", post(create_item).get(list_items))
        .route(
            "/items/{id}",
            get(get_item).put(replace_item).delete(delete_item),
        )
        .with_state(state)
}

type ApiResult<T> = Result<T, ApiError>;

fn store_of(state: &AppState) -> ApiResult<std::sync::MutexGuard<'_, Store>> {
    state.store.lock().map_err(|_| ApiError::StoreUnavailable)
}

/// `POST /items` -> 201 with the stored item, or 422 with every validation failure.
async fn create_item(
    State(state): State<AppState>,
    Json(payload): Json<CreateItem>,
) -> ApiResult<(StatusCode, Json<Item>)> {
    let errors = payload.validate();
    if !errors.is_empty() {
        return Err(ApiError::Validation(errors));
    }
    let stored = store_of(&state)?.insert(payload);
    Ok((StatusCode::CREATED, Json(stored)))
}

/// `GET /items` -> 200 with every item, ordered by id because the store is a `BTreeMap`.
async fn list_items(State(state): State<AppState>) -> ApiResult<Json<Vec<Item>>> {
    Ok(Json(store_of(&state)?.all()))
}

/// `GET /items/{id}` -> 200 or 404.
async fn get_item(State(state): State<AppState>, Path(id): Path<u64>) -> ApiResult<Json<Item>> {
    let store = store_of(&state)?;
    store
        .get(id)
        .cloned()
        .map(Json)
        .ok_or(ApiError::NotFound { id })
}

/// `PUT /items/{id}` -> 200 with the replaced item, 404 if it never existed, 422 if invalid.
async fn replace_item(
    State(state): State<AppState>,
    Path(id): Path<u64>,
    Json(payload): Json<CreateItem>,
) -> ApiResult<Json<Item>> {
    let errors = payload.validate();
    if !errors.is_empty() {
        return Err(ApiError::Validation(errors));
    }
    let mut store = store_of(&state)?;
    store
        .replace(id, payload)
        .map(Json)
        .ok_or(ApiError::NotFound { id })
}

/// `DELETE /items/{id}` -> 204 the first time, 404 after that.
async fn delete_item(State(state): State<AppState>, Path(id): Path<u64>) -> ApiResult<StatusCode> {
    let mut store = store_of(&state)?;
    store
        .remove(id)
        .map(|_| StatusCode::NO_CONTENT)
        .ok_or(ApiError::NotFound { id })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, header};
    use serde_json::Value;
    use tower::ServiceExt; // for `oneshot`

    /// One request through the real router. No socket, no port, no `sleep`.
    async fn call(
        app: Router,
        method: &str,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, Option<Value>) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/json")
            .body(match &body {
                Some(value) => Body::from(value.to_string()),
                None => Body::empty(),
            })
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json = if bytes.is_empty() {
            None
        } else {
            Some(serde_json::from_slice(&bytes).unwrap())
        };
        (status, json)
    }

    fn valid_item() -> Value {
        json!({ "name": "widget", "quantity": 3, "price_cents": 1250 })
    }

    fn app() -> Router {
        build_router(AppState::new())
    }

    #[tokio::test]
    async fn create_then_read_then_list() {
        let app = app();
        let (status, body) = call(app.clone(), "POST", "/items", Some(valid_item())).await;
        assert_eq!(status, StatusCode::CREATED);
        let created = body.unwrap();
        assert_eq!(created["id"], 1, "the server assigns the id");
        assert_eq!(created["name"], "widget");

        let (status, body) = call(app.clone(), "GET", "/items/1", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body.unwrap()["quantity"], 3);

        let (status, body) = call(app, "GET", "/items", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body.unwrap().as_array().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn validation_reports_every_bad_field_at_once() {
        let app = app();
        let payload = json!({ "name": "   ", "quantity": 0, "price_cents": 0 });
        let (status, body) = call(app.clone(), "POST", "/items", Some(payload)).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        let body = body.unwrap();
        let errors = body["errors"].as_array().unwrap();
        assert_eq!(errors.len(), 3, "all three problems in one response");
        let fields: Vec<&str> = errors
            .iter()
            .map(|e| e["field"].as_str().unwrap())
            .collect();
        assert_eq!(fields, ["name", "quantity", "price_cents"]);

        let (_, body) = call(app, "GET", "/items", None).await;
        assert_eq!(body.unwrap().as_array().unwrap().len(), 0, "nothing stored");
    }

    #[tokio::test]
    async fn an_unknown_id_is_a_404_with_the_id_in_the_body() {
        let app = app();
        let (status, body) = call(app.clone(), "GET", "/items/42", None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body.unwrap()["id"], 42);

        let (status, _) = call(app, "PUT", "/items/42", Some(valid_item())).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "PUT does not create");
    }

    #[tokio::test]
    async fn update_replaces_the_whole_resource() {
        let app = app();
        let (_, created) = call(app.clone(), "POST", "/items", Some(valid_item())).await;
        let id = created.unwrap()["id"].as_u64().unwrap();

        let replacement = json!({ "name": "gadget", "quantity": 9, "price_cents": 99 });
        let (status, body) = call(
            app.clone(),
            "PUT",
            &format!("/items/{id}"),
            Some(replacement),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let updated = body.unwrap();
        assert_eq!(updated["name"], "gadget");
        assert_eq!(updated["quantity"], 9);
        assert_eq!(updated["id"], id, "the id is the path's, not the body's");

        // A second PUT with an invalid body leaves the resource untouched.
        let bad = json!({ "name": "gadget", "quantity": 0, "price_cents": 99 });
        let (status, _) = call(app.clone(), "PUT", &format!("/items/{id}"), Some(bad)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        let (_, body) = call(app, "GET", &format!("/items/{id}"), None).await;
        assert_eq!(
            body.unwrap()["quantity"],
            9,
            "the failed PUT changed nothing"
        );
    }

    #[tokio::test]
    async fn delete_is_204_then_404() {
        let app = app();
        let (_, created) = call(app.clone(), "POST", "/items", Some(valid_item())).await;
        let id = created.unwrap()["id"].as_u64().unwrap();

        let (status, body) = call(app.clone(), "DELETE", &format!("/items/{id}"), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert!(body.is_none(), "204 has no body");

        let (status, _) = call(app.clone(), "DELETE", &format!("/items/{id}"), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "the second delete says so");
        let (status, _) = call(app, "GET", &format!("/items/{id}"), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn ids_are_assigned_in_order_and_listing_is_sorted() {
        let app = app();
        for name in ["one", "two", "three"] {
            let payload = json!({ "name": name, "quantity": 1, "price_cents": 1 });
            let (status, _) = call(app.clone(), "POST", "/items", Some(payload)).await;
            assert_eq!(status, StatusCode::CREATED);
        }
        let (_, body) = call(app, "GET", "/items", None).await;
        let items = body.unwrap();
        let names: Vec<&str> = items
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["one", "two", "three"]);
        assert_eq!(items[0]["id"], 1);
        assert_eq!(items[2]["id"], 3);
    }

    #[test]
    fn the_boundaries_of_every_rule_are_where_they_say() {
        let ok = CreateItem {
            name: "a".repeat(64),
            quantity: 1_000,
            price_cents: 100_000_000,
        };
        assert!(ok.validate().is_empty(), "the upper bounds are inclusive");

        let too_long = CreateItem {
            name: "a".repeat(65),
            ..CreateItem {
                name: String::new(),
                quantity: 1,
                price_cents: 1,
            }
        };
        assert_eq!(too_long.validate().len(), 1);
        assert_eq!(too_long.validate()[0].field, "name");
    }
}
