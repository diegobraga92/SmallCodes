# 017 — poll-based echo server

**Time:** 60 min · **Topics:** sockets, poll, non-blocking accept, event loops

## Problem

Implement a single-threaded TCP echo server with `poll(2)`.

- The constructor creates an IPv4 listener on `127.0.0.1` with port 0 (the
  kernel assigns a free port), sets `SO_REUSEADDR`, and makes the listener
  non-blocking.
- `serve(stop)` runs an event loop until `stop` is set: poll the listener and
  all clients with a short timeout (shutdown stays responsive), accept clients,
  echo received bytes back, and remove clients that close or error.
- Closing a client must not disturb the other connections.
- No blocking read/accept on the listener; partial `recv`/`send` must be handled.

## Follow-ups

- Why is `accept` in a loop until `EAGAIN` required on a non-blocking listener?
- What changes for large fan-out (`epoll` on Linux, `kqueue` on BSD/macOS)?
- How would you add backpressure or a max-clients limit?

## Deliverable

Implement `EchoServer` in `main.cpp`; the complete self-checking client is in `solution/main.cpp`, then:

```sh
cd "cpp/practices/017 --- poll_echo_server"
cmake -S . -B build && cmake --build build -j
# reference implementation and checks:
cd solution && cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/poll_echo_server
```

## Reference

The root is the starter (`main.cpp`); the complete self-checking reference lives
in `solution/`. Attempt the drill before opening it.
