//! A small HTTP client *trait* whose mock makes request logic testable without a
//! network. Code depends on "an HTTP client" rather than a concrete type, so the
//! seam can be faked in tests and swapped in production.

use std::collections::HashMap;

/// The seam that lets code depend on "an HTTP client" rather than a real one.
pub trait HttpClient {
    fn get(&self, url: &str) -> Result<String, String>;
}

/// Fetch a URL's body length through any [`HttpClient`].
pub fn fetch_length(client: &impl HttpClient, url: &str) -> Result<usize, String> {
    client.get(url).map(|body| body.len())
}

/// An in-memory client that answers from a route table — perfect for tests.
#[derive(Default)]
pub struct MockClient {
    routes: HashMap<String, String>,
}

impl MockClient {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn stub(&mut self, url: &str, body: &str) {
        self.routes.insert(url.to_string(), body.to_string());
    }
}

impl HttpClient for MockClient {
    fn get(&self, url: &str) -> Result<String, String> {
        self.routes
            .get(url)
            .cloned()
            .ok_or_else(|| format!("404 {url}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_client_drives_logic_without_a_network() {
        let mut client = MockClient::new();
        client.stub("https://example.test/", "hello");
        assert_eq!(fetch_length(&client, "https://example.test/"), Ok(5));
        assert_eq!(
            fetch_length(&client, "https://example.test/missing"),
            Err("404 https://example.test/missing".to_string())
        );
    }

    #[test]
    fn generic_over_any_client() {
        // A second implementation proves the call site depends only on the trait.
        struct AlwaysOk;
        impl HttpClient for AlwaysOk {
            fn get(&self, _url: &str) -> Result<String, String> {
                Ok("abc".to_string())
            }
        }
        assert_eq!(fetch_length(&AlwaysOk, "ignored"), Ok(3));
    }
}
