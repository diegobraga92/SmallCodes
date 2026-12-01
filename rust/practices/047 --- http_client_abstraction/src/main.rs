//! Demo: the same service driven by a mock and by a (simulated) real transport.

use http_client_abstraction::{HttpClient, Request, Response, Service, TransportError};

/// A "transport" that keeps a tiny in-memory database: no sockets, same trait.
struct InMemory {
    users: Vec<String>,
}

impl HttpClient for InMemory {
    fn send(&self, request: &Request) -> Result<Response, TransportError> {
        if request.method == http_client_abstraction::Method::Post {
            // The demo server hands out the next id and ignores the body; a real one would parse `name=`.
            return Ok(Response {
                status: 201,
                body: (self.users.len() + 1).to_string(),
            });
        }
        match request.path.strip_prefix("/users/") {
            Some(id) if self.users.iter().any(|user| user == id) => {
                Ok(Response::ok(&format!("id={id};name=user-{id}")))
            }
            _ => Ok(Response::status(404)),
        }
    }
}

fn main() {
    let service = Service::new(InMemory {
        users: vec![String::from("1"), String::from("2")],
    });

    println!("fetch 1: {:?}", service.fetch_user(1));
    println!("fetch 9: {:?}", service.fetch_user(9));
    println!("create:  {:?}", service.create_user("Ana Silva"));
}
