# actor-system

A Tokio actor-model demo: each actor owns private state, processes one message
at a time, and communicates only through channels. It shows spawning actors,
sending messages, replies, and supervision/shutdown patterns.

## Run

```sh
cd rust/projects/actor-system
cargo run --offline
```
