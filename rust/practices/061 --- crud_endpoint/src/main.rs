//! Serves the CRUD endpoint on 127.0.0.1:8080. The router is built by the library, so the
//! tests exercise exactly the same table without a socket.

use crud_endpoint::{AppState, build_router};

#[tokio::main]
async fn main() {
    let app = build_router(AppState::new());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080")
        .await
        .expect("bind 127.0.0.1:8080");
    println!("listening on http://127.0.0.1:8080/items");
    axum::serve(listener, app).await.expect("serve");
}
