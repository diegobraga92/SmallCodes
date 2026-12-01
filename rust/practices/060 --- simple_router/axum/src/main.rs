//! An axum router with one piece of state: in-memory users.
//!
//! The point of the item is the *separation* -- `build_router` declares the route
//! table, the handlers do the work, and the state is a plain struct behind an `Arc`
//! -- because that is what makes the routes testable without a socket. The actix
//! sibling under `../actix/` does the same job with a different framework so the two
//! can be compared.
//!
//! Everything is in memory on purpose: this is the routing exercise, and `055`/`057`
//! are where a real store and a real database arrive.

use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};

#[tokio::main]
async fn main() {
    let app = build_router(AppState::default());

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .expect("bind 3000");
    axum::serve(listener, app).await.expect("serve");
}

/// The route table. Separated from `main` so tests can build the same app.
fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/users", post(create_user))
        .route("/users/{id}", get(get_user))
        .with_state(state)
}

/// In-memory storage. Cloned per request by `State`, so the map lives behind `Arc`.
#[derive(Clone, Default)]
struct AppState {
    users: Arc<Mutex<std::collections::HashMap<u64, User>>>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct User {
    id: u64,
    name: String,
}

#[derive(Deserialize)]
struct CreateUserRequest {
    name: String,
}

/// `POST /users` -- allocates an id and stores the user.
async fn create_user(
    State(state): State<AppState>,
    Json(payload): Json<CreateUserRequest>,
) -> Json<User> {
    let mut users = state.users.lock().unwrap_or_else(|error| error.into_inner());

    // why: `max + 1`, not `len + 1`. They agree until the first delete or the first
    // failed insert, after which `len + 1` hands out an id that already exists and
    // silently overwrites a user. A real store uses a sequence; this is the in-memory
    // approximation that cannot collide.
    let id = users.keys().max().copied().unwrap_or(0) + 1;

    let user = User {
        id,
        name: payload.name,
    };
    users.insert(id, user.clone());

    Json(user)
}

/// `GET /users/{id}` -- 200 with the user, or 404.
async fn get_user(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> Result<Json<User>, StatusCode> {
    let users = state.users.lock().unwrap_or_else(|error| error.into_inner());

    match users.get(&id) {
        Some(user) => Ok(Json(user.clone())),
        None => Err(StatusCode::NOT_FOUND),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use tower::ServiceExt;

    fn router() -> Router {
        build_router(AppState::default())
    }

    fn post_user(name: &str) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri("/users")
            .header("content-type", "application/json")
            .body(Body::from(format!(r#"{{"name":"{name}"}}"#)))
            .expect("request")
    }

    fn get_user_request(id: &str) -> Request<Body> {
        Request::builder()
            .uri(format!("/users/{id}"))
            .body(Body::empty())
            .expect("request")
    }

    async fn body_json<T: serde::de::DeserializeOwned>(response: axum::response::Response) -> T {
        let bytes = to_bytes(response.into_body(), 64 * 1024)
            .await
            .expect("read body");
        serde_json::from_slice(&bytes).expect("valid json")
    }

    #[tokio::test]
    async fn create_then_fetch_round_trip() {
        // `oneshot` runs the router in-process: no port, no runtime, no timing.
        let app = router();

        let created: User = body_json(
            app.clone()
                .oneshot(post_user("ada"))
                .await
                .expect("post"),
        )
        .await;
        assert_eq!(
            created,
            User {
                id: 1,
                name: "ada".to_owned()
            }
        );

        let response = app
            .oneshot(get_user_request("1"))
            .await
            .expect("get");
        assert_eq!(response.status(), StatusCode::OK);
        let fetched: User = body_json(response).await;
        assert_eq!(fetched, created);
    }

    #[tokio::test]
    async fn ids_increment_and_do_not_collide() {
        let app = router();

        for (expected, name) in [(1, "ada"), (2, "grace"), (3, "alan")] {
            let created: User = body_json(
                app.clone()
                    .oneshot(post_user(name))
                    .await
                    .expect("post"),
            )
            .await;
            assert_eq!(created.id, expected);
            assert_eq!(created.name, name);
        }
    }

    #[tokio::test]
    async fn an_unknown_user_is_a_404() {
        let response = router()
            .oneshot(get_user_request("42"))
            .await
            .expect("get");
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_non_numeric_id_is_rejected_by_the_extractor() {
        // `Path<u64>` fails before the handler runs, so the status is the framework's
        // 400 -- which is the point of typed extractors.
        let response = router()
            .oneshot(get_user_request("not-a-number"))
            .await
            .expect("get");
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn malformed_json_is_a_400_and_does_not_poison_the_state() {
        let app = router();

        let bad = Request::builder()
            .method("POST")
            .uri("/users")
            .header("content-type", "application/json")
            .body(Body::from("{ not json"))
            .expect("request");
        assert_eq!(
            app.clone().oneshot(bad).await.expect("post").status(),
            StatusCode::BAD_REQUEST
        );

        // The failed request touched no state, so the first real user is still id 1.
        let created: User = body_json(
            app.oneshot(post_user("ada"))
                .await
                .expect("post"),
        )
        .await;
        assert_eq!(created.id, 1);
    }
}
