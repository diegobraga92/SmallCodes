//! Capstone: a small HTTP JSON service in Axum with shared state and full CRUD.
//! The whole router is exercised through `tower`'s `oneshot` in the tests — no
//! sockets, no ports, no flakiness. State lives behind a `Mutex<HashMap>`.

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
    pub id: u64,
    pub name: String,
}

/// The request body for creating an item.
#[derive(Debug, Deserialize)]
pub struct NewItem {
    pub name: String,
}

/// Shared application state.
#[derive(Clone, Default)]
pub struct AppState {
    items: Arc<Mutex<HashMap<u64, Item>>>,
    next_id: Arc<Mutex<u64>>,
}

impl AppState {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Build the router with all routes wired to `state`.
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/items", get(list_items).post(create_item))
        .route("/items/{id}", get(get_item).delete(delete_item))
        .with_state(state)
}

async fn list_items(State(state): State<AppState>) -> Json<Vec<Item>> {
    let items = state.items.lock().unwrap();
    let mut all: Vec<Item> = items.values().cloned().collect();
    all.sort_by_key(|item| item.id);
    Json(all)
}

async fn create_item(
    State(state): State<AppState>,
    Json(body): Json<NewItem>,
) -> (StatusCode, Json<Item>) {
    let id = {
        let mut next = state.next_id.lock().unwrap();
        *next += 1;
        *next
    };
    let item = Item {
        id,
        name: body.name,
    };
    state.items.lock().unwrap().insert(id, item.clone());
    (StatusCode::CREATED, Json(item))
}

async fn get_item(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> Result<Json<Item>, StatusCode> {
    state
        .items
        .lock()
        .unwrap()
        .get(&id)
        .cloned()
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn delete_item(State(state): State<AppState>, Path(id): Path<u64>) -> StatusCode {
    if state.items.lock().unwrap().remove(&id).is_some() {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::NOT_FOUND
    }
}
