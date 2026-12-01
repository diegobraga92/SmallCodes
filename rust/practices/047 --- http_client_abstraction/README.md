# 047 · HTTP client trait with a mock

The service holds a `HttpClient` trait object or generic, never a concrete client: its logic is testable with a
30-line double, and swapping the transport is one impl.

## Problem

- `HttpClient::send(&Request) -> Result<Response, TransportError>` — one method, two data types.
- `Service<C: HttpClient>` exposes `fetch_user(id)` and `create_user(name)` and maps status codes to its own errors.
- `ServiceError::{NotFound, Server(u16), Transport(TransportError), Decode(String)}`.
- A hand-written `MockClient` scripts responses and records the requests it received.
- `Service<Box<dyn HttpClient>>` must also work, so both impl shapes are exercised.

## Interface

```rust
pub enum Method { Get, Post }
pub struct Request { pub method: Method, pub path: String, pub headers: Vec<(String, String)>, pub body: Option<String> }
pub struct Response { pub status: u16, pub body: String }
pub enum TransportError { Timeout, ConnectionRefused, Other(String) }
pub enum ServiceError { NotFound, Server(u16), Transport(TransportError), Decode(String) }
pub struct User { pub id: u32, pub name: String }

pub trait HttpClient { fn send(&self, request: &Request) -> Result<Response, TransportError>; }
impl<T: HttpClient + ?Sized> HttpClient for Box<T>;   // forwarding, so the trait object works
impl<T: HttpClient + ?Sized> HttpClient for &T;

impl<C: HttpClient> Service<C> {
    pub fn new(client: C) -> Self;
    pub fn fetch_user(&self, id: u32) -> Result<User, ServiceError>;
    pub fn create_user(&self, name: &str) -> Result<u32, ServiceError>;
}
```

## Why this design

1. **The seam is one method, and that is what makes the double small.** A trait that mirrors `reqwest` (builders,
   streaming bodies, connection pools) needs a double that reimplements it, and the double then has its own bugs.
   `send(&Request)` is the smallest signature the service actually needs, and it is also the most stable part of the
   transport as the library underneath changes.
2. **The double is data, not a verification API.** `MockClient { responses, requests }` is a script plus a log, so a
   test asserts on plain values: `requests[0].path == "/users/7"`, `requests.len() == 2`. No macro-generated trait
   impl, no `mockall` dependency (which is not in this offline cache anyway), and a failure message that prints the
   request that was actually sent.
3. **Status mapping lives in the service, once.** Callers match `ServiceError::NotFound`; they never see a `404`.
   When the transport becomes gRPC or an in-process call, `fetch_user` keeps its signature and only the mapping moves.
   That is the difference between an abstraction and a wrapper.
4. **Transport errors and HTTP errors are different variants.** A timeout means "the request may have happened"; a 404
   means "it happened and there is nothing there". One is retryable (042), one is not, and a single `anyhow::Error`
   erases the distinction exactly where the retry policy needs it.
5. **A 200 with a bad body is `Decode`, not a panic.** Servers get upgraded before clients: a field renamed upstream
   must produce a typed error the caller can log, not an `unwrap` panic in a handler thread. The parser also refuses a
   body for the wrong id, which catches a proxy that rewrote the path.
6. **`create_user` sends an idempotency key.** A POST that times out may still have created the user; the key is what
   lets the server collapse a retry. Putting it in the request builder (not in the transport) keeps the retry-safe
   contract visible at the call site, which is where the retry decision will be made.
7. **`Box<dyn HttpClient>` needs a forwarding impl, and the item shows the cost.** Rust deliberately does not implement
   `Trait` for `Box<dyn Trait>` (it would allow a re-boxing coercion). Five lines of `impl<T: ?Sized> HttpClient for
   Box<T>` buy the runtime-chosen client without giving up the zero-cost generic one.

## Complexity

| operation | time | space |
|---|---|---|
| `fetch_user` / `create_user` | O(1) logic + the transport call | O(body) for the response |
| the mock | O(1) amortised (`Vec::remove(0)` is O(n) in the script length) | O(script + calls) |
| generic vs `dyn` | identical logic; `dyn` adds one vtable indirection per call | — |

The `Vec::remove(0)` in the mock is linear, which is fine for a three-element script and would be a `VecDeque` in a
double used for thousands of calls — a detail worth knowing when a test suite gets slow for a reason nobody expects.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Service depends on `reqwest::Client` directly | every test needs a socket, a port and a retry-on-flake policy | the trait seam |
| A trait with ten methods | the double becomes a second implementation of the transport | the one-method trait |
| Matching on `404` in the caller | the service's API leaks the protocol; every caller repeats the mapping | `a_404_becomes_not_found` |
| One error type for timeout and 404 | the retry policy retries a not-found, or skips a timeout | `a_transport_failure_is_not_an_http_failure` |
| `unwrap()` on the body | a server-side rename takes down a handler thread | `a_malformed_body_is_a_decode_error` |
| Trusting the id in the body | a proxy that rewrites paths silently returns the wrong user | `a_body_for_a_different_user_is_refused` |
| POST without an idempotency key | a retried create makes two users | `a_create_sends_a_post_with_an_idempotency_key` |
| A mock that panics when exhausted | the test fails with a panic instead of a transport error | `an_exhausted_script_is_a_transport_error` |
| `Box<dyn Trait>` assumed to implement `Trait` | the runtime-chosen client does not compile | the forwarding impls + `the_service_works_through_a_trait_object` |

## Follow-ups

- **A real `reqwest` impl** behind a `feature = "http"` gate, plus a smoke test against a local listener — the one
  place where "it compiles" is not evidence.
- **Retry and breaker composition**: `retry(policy, || service.fetch_user(id))` works unchanged because
  `ServiceError` distinguishes retryable from terminal (042 and 044 are the two halves of that).
- **A recording double for integration tests**: `ReplayingClient` that reads a JSON fixture of request/response pairs,
  so a failing production call can be frozen into a regression test verbatim.

## Drills

**S06 · Trait objects, generics and seams.** Exercise: add a `MockClient` mode that returns a different response per
path, and notice the script has to become a map — then decide whether the trait should grow a `send_json` method
(it should not). Then replace `Service<C>` with a generic `Service<C: HttpClient = Box<dyn HttpClient>>` default
parameter and check that both call sites still compile.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The C++ counterpart of this
number uses an abstract base class and a `FakeHttpClient`; the Rust version adds the forwarding impls that make the
trait object usable, and the idempotency-key detail. Written for this item: the one-method seam, the scripted double
with a request log, the `ServiceError` mapping, and the eleven tests.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
