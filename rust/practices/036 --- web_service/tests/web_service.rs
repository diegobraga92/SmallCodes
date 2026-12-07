use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::response::Response;
use serde_json::Value;
use tower::ServiceExt; // brings `.oneshot` into scope

use web_service::{app, AppState};

async fn json_body(response: Response) -> Value {
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn post(uri: &str, body: &str) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn get_req(uri: &str) -> Request<Body> {
    Request::builder().uri(uri).body(Body::empty()).unwrap()
}

#[tokio::test]
async fn full_crud_cycle() {
    let router = app(AppState::new());

    // Create.
    let created = router
        .clone()
        .oneshot(post("/items", r#"{"name":"widget"}"#))
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    let body = json_body(created).await;
    assert_eq!(body["name"], "widget");
    let id = body["id"].as_u64().unwrap();

    // Read one.
    let fetched = router
        .clone()
        .oneshot(get_req(&format!("/items/{id}")))
        .await
        .unwrap();
    assert_eq!(fetched.status(), StatusCode::OK);
    assert_eq!(json_body(fetched).await["name"], "widget");

    // List.
    let listed = router.clone().oneshot(get_req("/items")).await.unwrap();
    let all = json_body(listed).await;
    assert_eq!(all.as_array().unwrap().len(), 1);

    // Delete.
    let delete = Request::builder()
        .method("DELETE")
        .uri(format!("/items/{id}"))
        .body(Body::empty())
        .unwrap();
    let deleted = router.clone().oneshot(delete).await.unwrap();
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);

    // Gone afterwards.
    let missing = router
        .oneshot(get_req(&format!("/items/{id}")))
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn ids_are_unique_and_increasing() {
    let router = app(AppState::new());
    let mut ids = Vec::new();
    for name in ["a", "b", "c"] {
        let response = router
            .clone()
            .oneshot(post("/items", &format!(r#"{{"name":"{name}"}}"#)))
            .await
            .unwrap();
        ids.push(json_body(response).await["id"].as_u64().unwrap());
    }
    assert_eq!(ids, [1, 2, 3]);
}

#[tokio::test]
async fn deleting_missing_item_is_not_found() {
    let router = app(AppState::new());
    let delete = Request::builder()
        .method("DELETE")
        .uri("/items/999")
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(delete).await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
