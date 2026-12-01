//! A service written against a small transport trait, so its logic is testable without a socket.
//!
//! * **The trait is the seam, and it is deliberately tiny.** `HttpClient::send(&Request) -> Result<Response,
//!   TransportError>` is one method. A trait that mirrors `reqwest` (builders, streaming bodies, pools) would need a
//!   double that reimplements all of it; one method with two data types is enough for every test here and is the part
//!   that stays stable as the transport underneath changes.
//! * **A hand-written double beats a mock framework.** `MockClient` holds a script of responses and records the
//!   requests it was given: 30 lines, no macros, no `mockall` dependency, and — the important part — its behaviour is
//!   *explicit data* a test can assert on. "You called `GET /users/7` twice" is a fact about a `Vec<Request>`.
//! * **Status codes are mapped once, into the service's own error type.** Callers match on `ServiceError::NotFound`,
//!   not on `404`. When the transport changes (gRPC, an in-process call), the mapping is the only code that changes —
//!   which is the entire argument for the abstraction.
//! * **Transport failures are separate from HTTP failures.** "connection refused" and "404" are different events: one
//!   is retryable (item 042), the other is not, and only one of them means the request never reached a server.
//!   Collapsing them into one error type is how a retry loop ends up retrying 404s.
//! * **A 200 with a bad body is `Decode`, not a panic.** A server can be a version ahead of the client (item 046's
//!   problem from the other side), and a header-only `unwrap` turns that into a 500 in the caller.
//! * **`Service<C: HttpClient>` and `Box<dyn HttpClient>` both work.** The generic form is the default
//!   (monomorphised, zero cost); the trait object exists for a client chosen at runtime by config, and a test proves
//!   the service does not care which it got.

/// HTTP methods the service actually uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

impl Request {
    pub fn get(path: &str) -> Self {
        Self {
            method: Method::Get,
            path: path.to_owned(),
            headers: Vec::new(),
            body: None,
        }
    }

    pub fn post(path: &str, body: &str) -> Self {
        Self {
            method: Method::Post,
            path: path.to_owned(),
            headers: Vec::new(),
            body: Some(body.to_owned()),
        }
    }

    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: String,
}

impl Response {
    pub fn ok(body: &str) -> Self {
        Self {
            status: 200,
            body: body.to_owned(),
        }
    }

    pub fn status(status: u16) -> Self {
        Self {
            status,
            body: String::new(),
        }
    }
}

/// Why the request never produced a response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    Timeout,
    ConnectionRefused,
    Other(String),
}

/// The seam. One method, two data types, no lifetimes.
pub trait HttpClient {
    fn send(&self, request: &Request) -> Result<Response, TransportError>;
}

/// A boxed client is a client.
///
/// `why`: `Service<Box<dyn HttpClient>>` does **not** compile without this — `Box<dyn Trait>` does not implement
/// `Trait`, because that would let `Box<dyn Trait>` be coerced to `dyn Trait` again and re-boxed, which the compiler
/// refuses on purpose. Five lines of forwarding is the cost of having both a zero-cost generic `Service<C>` and a
/// runtime-chosen `Service<Box<dyn HttpClient>>`.
impl<T: HttpClient + ?Sized> HttpClient for Box<T> {
    fn send(&self, request: &Request) -> Result<Response, TransportError> {
        (**self).send(request)
    }
}

/// A borrowed client is a client too, so `Service<&C>` works in a loop or a test helper.
impl<T: HttpClient + ?Sized> HttpClient for &T {
    fn send(&self, request: &Request) -> Result<Response, TransportError> {
        (**self).send(request)
    }
}

/// The service's own error type: what its callers match on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    NotFound,
    Server(u16),
    Transport(TransportError),
    Decode(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub id: u32,
    pub name: String,
}

/// Application logic, written against the trait and nothing else.
pub struct Service<C: HttpClient> {
    client: C,
}

impl<C: HttpClient> Service<C> {
    pub fn new(client: C) -> Self {
        Self { client }
    }

    pub fn client(&self) -> &C {
        &self.client
    }

    pub fn fetch_user(&self, id: u32) -> Result<User, ServiceError> {
        let request = Request::get(&format!("/users/{id}"))
            .with_header("accept", "application/vnd.ladder+text");
        let response = self
            .client
            .send(&request)
            .map_err(ServiceError::Transport)?;
        match response.status {
            200 => parse_user(id, &response.body),
            404 => Err(ServiceError::NotFound),
            status => Err(ServiceError::Server(status)),
        }
    }

    pub fn create_user(&self, name: &str) -> Result<u32, ServiceError> {
        let request = Request::post("/users", &format!("name={name}"))
            // why: an idempotency key means a retried POST cannot create a second user. The key's value is the
            // caller's business, but the header has to be in the request for the server to honour it at all.
            .with_header("idempotency-key", name);
        let response = self
            .client
            .send(&request)
            .map_err(ServiceError::Transport)?;
        match response.status {
            201 => response
                .body
                .trim()
                .parse::<u32>()
                .map_err(|error| ServiceError::Decode(format!("expected a user id: {error}"))),
            status => Err(ServiceError::Server(status)),
        }
    }
}

fn parse_user(requested: u32, body: &str) -> Result<User, ServiceError> {
    let mut id = None;
    let mut name = None;
    for field in body.split(';') {
        let Some((key, value)) = field.split_once('=') else {
            return Err(ServiceError::Decode(format!("malformed field {field:?}")));
        };
        match key.trim() {
            "id" => {
                id =
                    Some(value.trim().parse::<u32>().map_err(|error| {
                        ServiceError::Decode(format!("bad id {value:?}: {error}"))
                    })?);
            }
            "name" => name = Some(value.trim().to_owned()),
            _ => {}
        }
    }
    match (id, name) {
        (Some(id), Some(name)) if id == requested => Ok(User { id, name }),
        (Some(id), Some(_)) => Err(ServiceError::Decode(format!(
            "asked for user {requested}, got user {id}"
        ))),
        _ => Err(ServiceError::Decode(String::from(
            "body is missing id or name",
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// The hand-written double: a script of responses plus a log of every request it received.
    struct MockClient {
        responses: RefCell<Vec<Result<Response, TransportError>>>,
        requests: RefCell<Vec<Request>>,
    }

    impl MockClient {
        fn new(responses: Vec<Result<Response, TransportError>>) -> Self {
            Self {
                responses: RefCell::new(responses),
                requests: RefCell::new(Vec::new()),
            }
        }

        fn requests(&self) -> Vec<Request> {
            self.requests.borrow().clone()
        }
    }

    impl HttpClient for MockClient {
        fn send(&self, request: &Request) -> Result<Response, TransportError> {
            self.requests.borrow_mut().push(request.clone());
            let mut responses = self.responses.borrow_mut();
            if responses.is_empty() {
                return Err(TransportError::Other(String::from(
                    "mock has no scripted response left",
                )));
            }
            responses.remove(0)
        }
    }

    #[test]
    fn a_200_is_parsed_into_a_user() {
        let service = Service::new(MockClient::new(vec![Ok(Response::ok(
            "id=7;name=Ana Silva",
        ))]));
        assert_eq!(
            service.fetch_user(7),
            Ok(User {
                id: 7,
                name: String::from("Ana Silva")
            })
        );
    }

    #[test]
    fn the_request_carries_the_path_and_the_accept_header() {
        let service = Service::new(MockClient::new(vec![Ok(Response::ok("id=7;name=Ana"))]));
        service.fetch_user(7).unwrap();
        let requests = service.client().requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, Method::Get);
        assert_eq!(requests[0].path, "/users/7");
        assert_eq!(
            requests[0].header("Accept"),
            Some("application/vnd.ladder+text")
        );
        assert_eq!(requests[0].body, None);
    }

    #[test]
    fn a_404_becomes_not_found() {
        let service = Service::new(MockClient::new(vec![Ok(Response::status(404))]));
        assert_eq!(service.fetch_user(99), Err(ServiceError::NotFound));
    }

    #[test]
    fn a_5xx_becomes_server_and_keeps_the_status() {
        let service = Service::new(MockClient::new(vec![Ok(Response::status(503))]));
        assert_eq!(service.fetch_user(1), Err(ServiceError::Server(503)));
    }

    #[test]
    fn a_transport_failure_is_not_an_http_failure() {
        let service = Service::new(MockClient::new(vec![Err(TransportError::Timeout)]));
        assert_eq!(
            service.fetch_user(1),
            Err(ServiceError::Transport(TransportError::Timeout)),
            "a timeout is retryable; a 404 is not, and the types say so"
        );
    }

    #[test]
    fn a_malformed_body_is_a_decode_error() {
        let service = Service::new(MockClient::new(vec![Ok(Response::ok("{json}"))]));
        match service.fetch_user(1) {
            Err(ServiceError::Decode(message)) => assert!(message.contains("malformed field")),
            other => panic!("expected a decode error, got {other:?}"),
        }
    }

    #[test]
    fn a_body_for_a_different_user_is_refused() {
        let service = Service::new(MockClient::new(vec![Ok(Response::ok("id=8;name=Ana"))]));
        match service.fetch_user(7) {
            Err(ServiceError::Decode(message)) => assert!(message.contains("asked for user 7")),
            other => panic!("expected a decode error, got {other:?}"),
        }
    }

    #[test]
    fn a_create_sends_a_post_with_an_idempotency_key() {
        let service = Service::new(MockClient::new(vec![Ok(Response {
            status: 201,
            body: String::from("42\n"),
        })]));
        assert_eq!(service.create_user("Ana Silva"), Ok(42));
        let request = &service.client().requests()[0];
        assert_eq!(request.method, Method::Post);
        assert_eq!(request.path, "/users");
        assert_eq!(request.body.as_deref(), Some("name=Ana Silva"));
        assert_eq!(request.header("idempotency-key"), Some("Ana Silva"));
    }

    #[test]
    fn two_calls_consume_two_scripted_responses() {
        let service = Service::new(MockClient::new(vec![
            Ok(Response::status(503)),
            Ok(Response::ok("id=7;name=Ana")),
        ]));
        assert_eq!(service.fetch_user(7), Err(ServiceError::Server(503)));
        assert_eq!(
            service.fetch_user(7).map(|user| user.name),
            Ok(String::from("Ana"))
        );
        assert_eq!(service.client().requests().len(), 2);
    }

    #[test]
    fn an_exhausted_script_is_a_transport_error() {
        let service = Service::new(MockClient::new(vec![]));
        assert_eq!(
            service.fetch_user(1),
            Err(ServiceError::Transport(TransportError::Other(
                String::from("mock has no scripted response left")
            ))),
            "an unexpected call fails loudly instead of hanging or panicking"
        );
    }

    #[test]
    fn the_service_works_through_a_trait_object() {
        // Runtime choice of client (config, feature flag) without changing the service.
        let client: Box<dyn HttpClient> =
            Box::new(MockClient::new(vec![Ok(Response::ok("id=1;name=Ada"))]));
        let service = Service::new(client);
        assert_eq!(
            service.fetch_user(1).map(|user| user.name),
            Ok(String::from("Ada"))
        );
    }
}
