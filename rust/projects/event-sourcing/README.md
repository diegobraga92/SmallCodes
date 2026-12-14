# event-sourcing

An in-memory event-sourcing and CQRS demo. A bank-account scenario records
events (opened, deposited, withdrawn), rebuilds state by replay, maintains a
projection and shows the audit trail plus a temporal query at an earlier
version.

## Run

```sh
cd rust/projects/event-sourcing
cargo run --offline
```
