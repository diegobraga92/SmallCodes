//! Async fn in traits, RPITIT and async-closure-shaped callables.

use std::future::Future;

#[allow(async_fn_in_trait)]
pub trait Fetcher {
    async fn fetch(&self, key: &str) -> Result<String, String>;
}

pub struct MemoryFetcher {
    value: String,
}

impl MemoryFetcher {
    pub fn new(value: &str) -> Self {
        Self { value: value.to_owned() }
    }
}

impl Fetcher for MemoryFetcher {
    async fn fetch(&self, _key: &str) -> Result<String, String> {
        Ok(self.value.clone())
    }
}

pub async fn fetch_twice<F: Fetcher>(fetcher: &F) -> Result<(String, String), String> {
    let first = fetcher.fetch("a").await?;
    let second = fetcher.fetch("b").await?;
    Ok((first, second))
}

pub trait Transformer {
    fn transform(&self, input: &str) -> impl Future<Output = String> + Send;
}

pub struct Upper;

impl Transformer for Upper {
    async fn transform(&self, input: &str) -> String {
        input.to_uppercase()
    }
}

pub async fn apply_async<F, Fut>(f: F, value: i32) -> i32
where
    F: Fn(i32) -> Fut,
    Fut: Future<Output = i32>,
{
    f(value).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn async_trait_methods_compose() {
        let fetcher = MemoryFetcher::new("value");
        assert_eq!(fetch_twice(&fetcher).await, Ok(("value".into(), "value".into())));
    }

    #[tokio::test]
    async fn rpitit_and_async_closure_shape() {
        assert_eq!(Upper.transform("abc").await, "ABC");
        assert_eq!(apply_async(|value| async move { value + 1 }, 4).await, 5);
    }
}
