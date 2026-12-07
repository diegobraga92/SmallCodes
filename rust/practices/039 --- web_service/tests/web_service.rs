use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::response::Response;
use serde_json::Value;
use tower::ServiceExt; // brings `.oneshot` into scope

use web_service::{app, AppState, JwtConfig, Repository, SqliteRepo};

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
    let bad = router.oneshot(get_req("/items", Some("garbage"))).await.unwrap();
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
