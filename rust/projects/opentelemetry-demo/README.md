# opentelemetry-demo

An observability demo with OpenTelemetry: distributed spans, attributes and
events, counters/histograms, structured `tracing` logs and context propagation
across async boundaries, exporting through OTLP to a collector (Jaeger, Tempo,
etc.).

## Run

```sh
cd rust/projects/opentelemetry-demo
cargo run --offline
```

Set the OTLP endpoint as described in `src/main.rs`; without a collector the
demo still exercises the instrumentation locally.
