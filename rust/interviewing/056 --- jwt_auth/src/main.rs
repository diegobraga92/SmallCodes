use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;
use sqlx::{SqlitePool, prelude::FromRow, sqlite::SqlitePoolOptions};
use tokio::net::TcpListener;

#[derive(Clone)]
struct AppState {
    db: SqlitePool,
}

#[derive(Serialize, FromRow)]
struct Note {
    id: i64,
    author: String,
    content: String,
}

async fn list_nodes(State(state): State<AppState>) -> Json<Vec<Note>> {
    let notes = sqlx::query_as::<_, Note>("SELECT id, author, content FROM notes ORDER BY id")
        .fetch_all(&state.db)
        .await
        .unwrap();

    Json(notes)
}

#[tokio::main]
async fn main() {
    let db = SqlitePoolOptions::new()
        .max_connections(5)
        .connect("sqlite://app.db?mode=rwc")
        .await
        .unwrap();

    sqlx::query(
        "CREATE TABLE notes (id INTEGER PRIMARY KEY AUTOINCREMENT, author TEXT NOT NULL, content TEXT NOT NULL)"
    )
    .execute(&db)
    .await.unwrap();

    let state = AppState { db };

    let app = Router::new()
        .route("/notes", get(list_nodes))
        .with_state(state);

    let listener = TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
