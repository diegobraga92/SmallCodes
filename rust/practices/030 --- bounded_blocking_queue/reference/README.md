# reference — non-compiled concurrency prototype

`rust_conc.rs` is the original one-file sketch this item was seeded from: a tokio program
that walks a directory, spawns blocking threads to unzip archives and uses a `oneshot`
channel to report completion. It is *not* the bounded blocking queue and it is not built
here — it has no manifest, and its `tokio`/`zip` dependencies belong to the sketch, not to
the item.

Read it as the "before" picture: raw `thread::spawn` plus async I/O with no bound, no
backpressure and no shutdown protocol. The item itself is the same problem with the
coordination made explicit.
