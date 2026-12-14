# kafka-event-processor

A self-contained demo of event-streaming patterns: producer/consumer loops,
topic-based routing, consumer groups, at-least-once delivery, dead-letter queues
and idempotent processing. The patterns are simulated in-process so the example
runs without a broker.

## Run

```sh
cd rust/projects/kafka-event-processor
cargo run --offline
```
