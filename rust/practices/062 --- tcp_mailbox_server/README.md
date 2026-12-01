# 062 — TCP mailbox server

## Problem

A line-oriented TCP server with two commands: `PUBLISH <payload>` appends to a shared mailbox and
answers `OK`; `RETRIEVE` pops the oldest message or answers `EMPTY`. Many clients, one queue. The
question is where the protocol ends and the I/O begins.

## Interface

```rust
enum Reply { Ok, Value(String), Empty, Error(&'static str) }

handle_command(line: &str, queue: &mut VecDeque<String>) -> Reply   // pure, testable
handle_client(stream: TcpStream, queue: &Mutex<VecDeque<String>>) -> io::Result<()>
serve(listener: TcpListener) -> io::Result<()>                      // one scoped thread per client
```

## Why this design

1. **The protocol is a function, not a socket loop.** `handle_command` takes a line and a queue and
   returns a `Reply`, so every rule — FIFO order, `EMPTY`, `ERR`, CRLF, empty payload — is a unit
   test with no port, no thread and no timing. The original parsed inside `handle_client`, which
   is why it had no tests at all.
2. **`thread::scope` per connection, not `thread::spawn` + `Arc`.** The queue is a plain
   `&Mutex<VecDeque<_>>`; no `Arc`, no reference counting, and the scope enforces that no
   connection outlives the server. The original carried three variants of this (`#[allow(dead_code)]`
   on two of them) — the scoped one is the version worth keeping, and the README records the
   trade: `spawn` is what you need if connections must outlive the accept loop.
3. **The lock covers the mutation, not the socket write.** `handle_command` runs inside a block
   that releases the mutex before `write_reply`. Holding it across `write_all` would make every
   client wait for the slowest client's socket buffer to drain.
4. **An accept error does not kill the server.** `let Ok(stream) = stream else { continue }`:
   a connection reset or a temporary file-descriptor shortage is a per-connection event, not a
   reason to stop listening.
5. **`PUBLISH` with no payload is refused.** `strip_prefix("PUBLISH ")` yields `""` for
   `"PUBLISH "`, and storing it would create a mailbox entry indistinguishable from a cancelled
   one. The error names the reason, and the test asserts that nothing was stored.

## Complexity

| | |
|---|---|
| one command | O(len(payload)) to copy it into the queue |
| queue | O(messages) memory, **unbounded** — see below |
| connections | one OS thread each, blocked in `read_line` |

## What breaks

- **At-most-once delivery.** `RETRIEVE` pops the message *before* writing it; if the write fails
  or the client disconnects, the message is gone. A real mailbox needs peek-then-acknowledge, or
  a per-client in-flight list.
- **Unbounded growth.** Nothing limits the queue: a publisher that outpaces consumers is an OOM.
  Bounded capacity plus a `FULL` reply (or item `030`'s blocking queue) is the fix.
- **One thread per connection.** A thousand idle clients is a thousand threads. `tokio` with
  `BufReader::read_line` and a `Mutex<VecDeque>` would hold the same semantics with one thread —
  and the same unbounded queue.
- **No framing limits.** A client that sends a 10 MB line with no newline makes `read_line`
  allocate 10 MB. A maximum line length is the missing guard, and it is cheap.
- **A final unterminated line is processed.** `read_line` reports it as data, so `PUBLISH hi`
  without a newline still stores `hi` — deliberate, and different from the original, which
  silently dropped it.
- **No authentication or per-user mailboxes.** Any client can read any message; that is the
  exercise's scope, not an oversight.
- **`Mutex` poisoning.** Recovered with `into_inner`, on the same argument as `030`: the queue's
  invariant is a `VecDeque`, which a panic cannot leave half-updated.

## Follow-ups

1. **Acknowledgement-based delivery**: `RETRIEVE` hands out an id, `ACK <id>` removes it, and an
   unacknowledged message returns to the queue after a timeout.
2. **A bounded queue** with a `FULL` reply, plus a test that a flood is refused rather than
   buffered.
3. **An async rewrite** with `tokio::net::TcpListener` and a per-connection task, which removes
   the thread-per-client cost and makes a `select!`-based idle timeout possible.
4. **Persistence** (append-only log, replay on start) — the point where an in-memory queue stops
   being enough, and the natural bridge to `057`.

## Drills

[`X01`](../../README.md#x01--borrow-checker-archaeology) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original was 141 lines with three server variants, one of them `#[allow(dead_code)]`, parsing
inline in the socket loop and a hand-run `nc` recipe as its only verification. It is now one
`serve`, a pure `handle_command` returning a `Reply`, poison-recovering locks, a rejected empty
payload, and six tests — including an end-to-end round trip over an ephemeral port that asserts
`OK`, `hello`, `EMPTY` and `ERR unknown command` in order.
