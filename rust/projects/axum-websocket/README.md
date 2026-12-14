# axum-websocket

An Axum WebSocket chat server: HTTP upgrade to WebSocket, bidirectional
streaming, broadcast to every connected client, concurrent connection handling
and graceful disconnect cleanup.

## Run

```sh
cd rust/projects/axum-websocket
cargo run --offline
```

Then open the static page in `static/index.html` (served by the app) in two
browser tabs to chat.
