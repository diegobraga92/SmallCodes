//! In-memory URL shortener: base62 codes, aliases, validation and Axum routes.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

const ALPHABET: &[u8; 62] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

pub fn encode_base62(mut value: u64) -> String {
    if value == 0 {
        return "0".to_string();
    }
    let mut digits = Vec::new();
    while value > 0 {
        digits.push(ALPHABET[(value % 62) as usize]);
        value /= 62;
    }
    digits.reverse();
    String::from_utf8(digits).expect("base62 alphabet is ASCII")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortened {
    pub code: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortenError {
    InvalidUrl,
    InvalidAlias,
    AliasTaken,
}

impl fmt::Display for ShortenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShortenError::InvalidUrl => write!(f, "url must be an http(s) URL"),
            ShortenError::InvalidAlias => write!(f, "invalid alias"),
            ShortenError::AliasTaken => write!(f, "alias is already in use"),
        }
    }
}

impl std::error::Error for ShortenError {}

fn validate_url(raw: &str) -> Result<String, ShortenError> {
    let url = raw.trim();
    if url.len() > 2048 {
        return Err(ShortenError::InvalidUrl);
    }
    if url
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return Err(ShortenError::InvalidUrl);
    }
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or(ShortenError::InvalidUrl)?;
    if rest.is_empty() || rest.starts_with('/') {
        return Err(ShortenError::InvalidUrl);
    }
    Ok(url.to_string())
}

fn validate_alias(raw: &str) -> Result<String, ShortenError> {
    let alias = raw.trim();
    if alias.is_empty() || alias.len() > 32 || alias == "shorten" {
        return Err(ShortenError::InvalidAlias);
    }
    if !alias
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err(ShortenError::InvalidAlias);
    }
    Ok(alias.to_string())
}

struct Inner {
    next_id: u64,
    entries: HashMap<String, String>,
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            next_id: 1,
            entries: HashMap::new(),
        }
    }
}

#[derive(Clone, Default)]
pub struct Shortener {
    inner: Arc<Mutex<Inner>>,
}

impl Shortener {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn shorten(&self, url: &str, alias: Option<&str>) -> Result<Shortened, ShortenError> {
        let url = validate_url(url)?;
        let alias = match alias {
            Some(raw) => Some(validate_alias(raw)?),
            None => None,
        };
        let mut inner = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let code = match alias {
            Some(code) => {
                if inner.entries.contains_key(&code) {
                    return Err(ShortenError::AliasTaken);
                }
                code
            }
            None => loop {
                let candidate = encode_base62(inner.next_id);
                inner.next_id = inner.next_id.saturating_add(1);
                if !inner.entries.contains_key(&candidate) {
                    break candidate;
                }
            },
        };
        inner.entries.insert(code.clone(), url.clone());
        Ok(Shortened { code, url })
    }

    pub fn resolve(&self, code: &str) -> Option<String> {
        let inner = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        inner.entries.get(code).cloned()
    }

    pub fn len(&self) -> usize {
        let inner = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        inner.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Debug)]
pub enum ApiError {
    InvalidUrl,
    InvalidAlias,
    AliasTaken,
    NotFound,
}

impl From<ShortenError> for ApiError {
    fn from(err: ShortenError) -> Self {
        match err {
            ShortenError::InvalidUrl => ApiError::InvalidUrl,
            ShortenError::InvalidAlias => ApiError::InvalidAlias,
            ShortenError::AliasTaken => ApiError::AliasTaken,
        }
    }
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: &'static str,
    message: &'static str,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, error, message) = match self {
            ApiError::InvalidUrl => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_url",
                "url must be an http(s) URL",
            ),
            ApiError::InvalidAlias => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_alias",
                "alias must be 1-32 ASCII letters, digits, '-' or '_' and not 'shorten'",
            ),
            ApiError::AliasTaken => (
                StatusCode::CONFLICT,
                "alias_taken",
                "alias is already in use",
            ),
            ApiError::NotFound => (
                StatusCode::NOT_FOUND,
                "not_found",
                "short code not found",
            ),
        };
        (status, Json(ErrorBody { error, message })).into_response()
    }
}

#[derive(Clone, Default)]
pub struct AppState {
    pub shortener: Shortener,
}

impl AppState {
    pub fn new(shortener: Shortener) -> Self {
        Self { shortener }
    }
}

#[derive(Debug, Deserialize)]
pub struct ShortenRequest {
    pub url: String,
    #[serde(default)]
    pub alias: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ShortenResponse {
    pub code: String,
    pub url: String,
}

async fn shorten(
    State(state): State<AppState>,
    Json(req): Json<ShortenRequest>,
) -> Result<(StatusCode, Json<ShortenResponse>), ApiError> {
    let shortened = state
        .shortener
        .shorten(&req.url, req.alias.as_deref())
        .map_err(ApiError::from)?;
    Ok((
        StatusCode::CREATED,
        Json(ShortenResponse {
            code: shortened.code,
            url: shortened.url,
        }),
    ))
}

async fn follow(
    State(state): State<AppState>,
    Path(code): Path<String>,
) -> Result<Redirect, ApiError> {
    let url = state.shortener.resolve(&code).ok_or(ApiError::NotFound)?;
    Ok(Redirect::to(&url))
}

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/shorten", post(shorten))
        .route("/{code}", get(follow))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode, header::LOCATION};
    use axum::response::Response;
    use serde_json::Value;
    use tower::ServiceExt;

    fn router() -> Router {
        app(AppState::default())
    }

    fn post_shorten(body: &str) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri("/shorten")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    }

    fn get_code(uri: &str) -> Request<Body> {
        Request::builder().uri(uri).body(Body::empty()).unwrap()
    }

    async fn json_body(response: Response) -> Value {
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[test]
    fn base62_encodes_expected_values() {
        assert_eq!(encode_base62(0), "0");
        assert_eq!(encode_base62(1), "1");
        assert_eq!(encode_base62(10), "a");
        assert_eq!(encode_base62(61), "Z");
        assert_eq!(encode_base62(62), "10");
        assert_eq!(encode_base62(3843), "ZZ");
    }

    #[test]
    fn shortener_generates_sequential_codes_and_resolves() {
        let shortener = Shortener::new();
        let first = shortener.shorten("https://example.com/one", None).unwrap();
        let second = shortener.shorten("  http://example.com/two  ", None).unwrap();
        assert_eq!(first.code, "1");
        assert_eq!(second.code, "2");
        assert_eq!(second.url, "http://example.com/two");
        assert_eq!(
            shortener.resolve("1").as_deref(),
            Some("https://example.com/one")
        );
        assert_eq!(shortener.resolve("missing"), None);
        assert_eq!(shortener.len(), 2);
        assert!(!shortener.is_empty());
    }

    #[test]
    fn shortener_validates_urls_and_aliases() {
        let shortener = Shortener::new();
        assert_eq!(
            shortener.shorten("ftp://example.com", None),
            Err(ShortenError::InvalidUrl)
        );
        assert_eq!(
            shortener.shorten("https://", None),
            Err(ShortenError::InvalidUrl)
        );
        assert_eq!(
            shortener.shorten("https://example.com/a b", None),
            Err(ShortenError::InvalidUrl)
        );
        assert_eq!(
            shortener.shorten("https://example.com", Some("")),
            Err(ShortenError::InvalidAlias)
        );
        assert_eq!(
            shortener.shorten("https://example.com", Some("bad alias")),
            Err(ShortenError::InvalidAlias)
        );
        assert_eq!(
            shortener.shorten("https://example.com", Some("shorten")),
            Err(ShortenError::InvalidAlias)
        );
        let custom = shortener
            .shorten("https://example.com/docs", Some("docs"))
            .unwrap();
        assert_eq!(custom.code, "docs");
        assert_eq!(
            shortener.shorten("https://example.com/other", Some("docs")),
            Err(ShortenError::AliasTaken)
        );
    }

    #[test]
    fn auto_codes_skip_existing_aliases() {
        let shortener = Shortener::new();
        shortener
            .shorten("https://example.com/alias", Some("1"))
            .unwrap();
        let auto = shortener.shorten("https://example.com/auto", None).unwrap();
        assert_eq!(auto.code, "2");
    }

    #[tokio::test]
    async fn api_shortens_and_redirects() {
        let app = router();
        let created = app
            .clone()
            .oneshot(post_shorten(r#"{"url":"https://example.com/hello"}"#))
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);
        let body = json_body(created).await;
        assert_eq!(body["code"], "1");
        assert_eq!(body["url"], "https://example.com/hello");

        let redirect = app.oneshot(get_code("/1")).await.unwrap();
        assert_eq!(redirect.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            redirect
                .headers()
                .get(LOCATION)
                .unwrap()
                .to_str()
                .unwrap(),
            "https://example.com/hello"
        );
    }

    #[tokio::test]
    async fn api_handles_alias_conflict_missing_code_and_validation() {
        let app = router();
        let custom = app
            .clone()
            .oneshot(post_shorten(
                r#"{"url":"https://example.com/docs","alias":"docs"}"#,
            ))
            .await
            .unwrap();
        assert_eq!(custom.status(), StatusCode::CREATED);

        let duplicate = app
            .clone()
            .oneshot(post_shorten(
                r#"{"url":"https://example.com/other","alias":"docs"}"#,
            ))
            .await
            .unwrap();
        assert_eq!(duplicate.status(), StatusCode::CONFLICT);
        assert_eq!(json_body(duplicate).await["error"], "alias_taken");

        let redirect = app.clone().oneshot(get_code("/docs")).await.unwrap();
        assert_eq!(redirect.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            redirect
                .headers()
                .get(LOCATION)
                .unwrap()
                .to_str()
                .unwrap(),
            "https://example.com/docs"
        );

        let missing = app.clone().oneshot(get_code("/missing")).await.unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        assert_eq!(json_body(missing).await["error"], "not_found");

        let bad_url = app
            .clone()
            .oneshot(post_shorten(r#"{"url":"ftp://example.com"}"#))
            .await
            .unwrap();
        assert_eq!(bad_url.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(json_body(bad_url).await["error"], "invalid_url");

        let bad_alias = app
            .oneshot(post_shorten(
                r#"{"url":"https://example.com","alias":"bad alias"}"#,
            ))
            .await
            .unwrap();
        assert_eq!(bad_alias.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(json_body(bad_alias).await["error"], "invalid_alias");
    }
}



