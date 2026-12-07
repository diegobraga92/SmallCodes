//! Two production-facing ideas: data parallelism with scoped threads (no
//! `'static` bounds, no external crate), and a small HTTP client *trait* whose
//! mock makes request logic testable without a network. A versioned wire message
//! rounds it out.

use std::collections::HashMap;
use std::thread;

/// Map `f` over `data` using up to `workers` scoped threads, preserving order.
pub fn parallel_map<T, R, F>(data: &[T], workers: usize, f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    if data.is_empty() {
        return Vec::new();
    }
    let workers = workers.clamp(1, data.len());
    let chunk_size = data.len().div_ceil(workers);
    // `thread::scope` lets the workers borrow `data` and `f` without `'static`.
    thread::scope(|scope| {
        let handles: Vec<_> = data
            .chunks(chunk_size)
            .map(|chunk| scope.spawn(|| chunk.iter().map(|item| f(item)).collect::<Vec<R>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("worker panicked"))
            .collect()
    })
}

/// Parallel sum via [`parallel_map`].
pub fn parallel_sum(data: &[i64], workers: usize) -> i64 {
    parallel_map(data, workers, |&x| x).into_iter().sum()
}

/// A simple versioned message: `v{version};{body}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub version: u8,
    pub body: String,
}

impl Message {
    pub fn new(version: u8, body: &str) -> Self {
        Message {
            version,
            body: body.to_string(),
        }
    }

    pub fn encode(&self) -> String {
        format!("v{};{}", self.version, self.body)
    }

    pub fn decode(text: &str) -> Result<Message, String> {
        let (head, body) = text.split_once(';').ok_or("missing ';' separator")?;
        let version = head
            .strip_prefix('v')
            .ok_or("message must start with 'v'")?
            .parse::<u8>()
            .map_err(|_| "invalid version number".to_string())?;
        Ok(Message {
            version,
            body: body.to_string(),
        })
    }
}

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
