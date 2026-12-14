# Rust projects

Longer multi-file / multi-crate projects. Unlike `../practices/`, these are not
single-sitting interview drills: they integrate several mechanisms and may need
external services or cached dependencies.

| Project | Focus |
|---------|-------|
| [actor-system](actor-system) | Tokio actor model: isolated state and message passing. |
| [async-service](async-service) | Bounded workers, graceful shutdown, timeouts, async traits. |
| [axum-webserver](axum-webserver) | Axum + Diesel/Postgres web server from the Zero to Production style. |
| [axum-websocket](axum-websocket) | WebSocket chat server with upgrade and broadcast handling. |
| [event-sourcing](event-sourcing) | In-memory event store, CQRS projection and audit log demo. |
| [jwt-auth](jwt-auth) | Axum JWT auth with bcrypt hashing and role-based access. |
| [kafka-event-processor](kafka-event-processor) | Event streaming patterns: producers, consumers, DLQ, idempotency. |
| [lockfree-spsc-queue](lockfree-spsc-queue) | Lock-free single-producer/single-consumer queue with atomics. |
| [log-pipeline](log-pipeline) | CLI bounded log ingest: ring buffer, parser, worker pool, summaries. |
| [logging-and-tracing](logging-and-tracing) | Thread-safe levelled logger and RAII spans. |
| [metrics-registry](metrics-registry) | Counters, gauges and histograms in one registry. |
| [mini-async-executor](mini-async-executor) | `block_on`, waker, ready queue and cooperative yielding. |
| [opentelemetry-demo](opentelemetry-demo) | Tracing, metrics and structured logs with OTLP export. |
| [proc-macros](proc-macros) | Workspace with a `syn`/`quote` derive macro and a consumer crate. |
| [rust-payment-engine](rust-payment-engine) | CSV payment engine CLI with deposits, withdrawals and disputes. |
| [rust-rocket-newsletter](rust-rocket-newsletter) | Rocket newsletter service. |
| [taskflow](taskflow) | Event-driven task processing: clean architecture, CQRS, gRPC. |
| [web-service](web-service) | Axum + SQLite + JWT CRUD JSON service with a `Repository` seam. |
| [ZeroToProd](ZeroToProd) | Zero to Production book workspace. |

Build or test a project from its own directory (see the directory's README and
`Cargo.toml`). Some demos need a running database, Kafka or OTLP collector; the
comment header in `src/main.rs` describes what each example simulates.
