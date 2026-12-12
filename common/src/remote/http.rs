//! The split between Rust and the platform for HTTP.
//!
//! The platform transport (OkHttp, URLSession) only moves bytes: it sends the request it is
//! given and returns status, headers and body. Everything that should behave the same on
//! every platform lives here: URLs, default headers, the deadline, retries with backoff,
//! `Retry-After`, status checks and JSON decoding. Swapping the transport (for example for a
//! `reqwest` one on desktop) does not change any of that.

use crate::error::CoreError;
use crate::runtime;
use serde::de::DeserializeOwned;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Delete,
}

impl HttpMethod {
    /// Only idempotent requests are retried automatically.
    fn is_idempotent(self) -> bool {
        matches!(self, Self::Get | Self::Put | Self::Delete)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
pub struct HttpHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
pub struct HttpRequest {
    pub method: HttpMethod,
    pub url: String,
    pub headers: Vec<HttpHeader>,
    pub body: Option<Vec<u8>>,
    /// The transport should give up after this long. Rust also enforces it, so a transport
    /// that ignores it still cannot hang a request.
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
pub struct HttpResponse {
    pub status: u16,
    #[cfg_attr(feature = "ffi", uniffi(default))]
    pub headers: Vec<HttpHeader>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|h| h.name.eq_ignore_ascii_case(name)).map(|h| h.value.as_str())
    }
}

/// HTTP transport supplied by the platform. It must not retry, follow its own timeouts
/// shorter than `timeout_ms`, or decode anything: it reports what the server sent, and
/// returns `CoreError::Network` when no response arrived.
#[cfg(not(target_arch = "wasm32"))]
#[cfg_attr(feature = "ffi", uniffi::export(with_foreign))]
#[async_trait::async_trait]
pub trait HttpTransport: Send + Sync {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, CoreError>;
}

/// The browser's `fetch` futures cannot move between threads, and there is only one thread.
#[cfg(target_arch = "wasm32")]
#[async_trait::async_trait(?Send)]
pub trait HttpTransport {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, CoreError>;
}

#[derive(Debug, Clone)]
pub(crate) struct HttpPolicy {
    pub timeout: Duration,
    pub max_attempts: u32,
    pub base_delay: Duration,
    pub max_delay: Duration,
    pub user_agent: String,
}

impl Default for HttpPolicy {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(15),
            max_attempts: 3,
            base_delay: Duration::from_millis(500),
            max_delay: Duration::from_secs(10),
            user_agent: format!("PeopleInSpace/{} (common)", env!("CARGO_PKG_VERSION")),
        }
    }
}

/// The HTTP client the rest of the core uses. Cheap to clone.
#[derive(Clone)]
pub(crate) struct Api {
    transport: Arc<dyn HttpTransport>,
    policy: Arc<HttpPolicy>,
}

impl Api {
    pub fn new(transport: Arc<dyn HttpTransport>, policy: HttpPolicy) -> Self {
        Self { transport, policy: Arc::new(policy) }
    }

    pub async fn get_json<T: DeserializeOwned>(&self, url: String) -> Result<T, CoreError> {
        let response = self.send(HttpMethod::Get, url).await?;
        Ok(serde_json::from_slice(&response.body)?)
    }

    pub(crate) async fn send(&self, method: HttpMethod, url: String) -> Result<HttpResponse, CoreError> {
        let request = HttpRequest {
            method,
            url,
            headers: vec![
                HttpHeader { name: "Accept".into(), value: "application/json".into() },
                HttpHeader { name: "User-Agent".into(), value: self.policy.user_agent.clone() },
            ],
            body: None,
            timeout_ms: self.policy.timeout.as_millis() as u64,
        };
        let attempts = if method.is_idempotent() { self.policy.max_attempts.max(1) } else { 1 };

        let mut attempt = 1;
        loop {
            let error = match runtime::timeout(self.policy.timeout, self.transport.send(request.clone())).await {
                None => CoreError::Timeout,
                Some(Err(e)) => e,
                Some(Ok(response)) if (200..300).contains(&response.status) => return Ok(response),
                Some(Ok(response)) => CoreError::from(response),
            };
            if attempt >= attempts || !error.is_retryable() {
                return Err(error);
            }
            let delay = error.retry_after().unwrap_or_else(|| self.backoff(attempt));
            runtime::sleep(delay.min(self.policy.max_delay)).await;
            attempt += 1;
        }
    }

    /// base, 2×base, 4×base, … capped at `max_delay`.
    fn backoff(&self, attempt: u32) -> Duration {
        self.policy.base_delay.saturating_mul(1 << (attempt - 1).min(16))
    }
}

impl From<HttpResponse> for CoreError {
    fn from(r: HttpResponse) -> Self {
        CoreError::Http { status: r.status, retry_after_secs: r.header("Retry-After").and_then(|v| v.trim().parse().ok()) }
    }
}

impl CoreError {
    fn is_retryable(&self) -> bool {
        match self {
            Self::Network { .. } | Self::Timeout => true,
            Self::Http { status, .. } => *status == 429 || *status >= 500,
            _ => false,
        }
    }

    /// The server's `Retry-After`, in seconds, when it sent one.
    fn retry_after(&self) -> Option<Duration> {
        match self {
            Self::Http { retry_after_secs: Some(secs), .. } => Some(Duration::from_secs(*secs)),
            _ => None,
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::Mutex;
    use std::time::Instant;

    /// Plays back scripted outcomes and records every request it gets.
    struct Scripted {
        outcomes: Mutex<VecDeque<Result<HttpResponse, CoreError>>>,
        requests: Mutex<Vec<HttpRequest>>,
        hang: bool,
    }

    impl Scripted {
        fn new(outcomes: Vec<Result<HttpResponse, CoreError>>) -> Arc<Self> {
            Arc::new(Self { outcomes: Mutex::new(outcomes.into()), requests: Mutex::new(vec![]), hang: false })
        }
        fn calls(&self) -> usize {
            self.requests.lock().unwrap().len()
        }
    }

    #[async_trait::async_trait]
    impl HttpTransport for Scripted {
        async fn send(&self, request: HttpRequest) -> Result<HttpResponse, CoreError> {
            self.requests.lock().unwrap().push(request);
            if self.hang {
                tokio::time::sleep(Duration::from_secs(30)).await;
            }
            self.outcomes.lock().unwrap().pop_front().expect("no scripted outcome left")
        }
    }

    fn status(code: u16) -> Result<HttpResponse, CoreError> {
        Ok(HttpResponse { status: code, headers: vec![], body: br#"{"ok":true}"#.to_vec() })
    }

    fn offline() -> Result<HttpResponse, CoreError> {
        Err(CoreError::Network { reason: "offline".into() })
    }

    fn policy() -> HttpPolicy {
        HttpPolicy {
            timeout: Duration::from_secs(2),
            max_attempts: 3,
            base_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(100),
            user_agent: "test-agent".into(),
        }
    }

    #[derive(serde::Deserialize, Debug)]
    struct Ok_ {
        ok: bool,
    }

    #[tokio::test]
    async fn sends_default_headers_and_the_deadline() {
        let t = Scripted::new(vec![status(200)]);
        let body: Ok_ = Api::new(t.clone(), policy()).get_json("https://x/y".into()).await.unwrap();
        assert!(body.ok);
        let req = t.requests.lock().unwrap()[0].clone();
        assert_eq!((req.method, req.url.as_str(), req.timeout_ms, req.body), (HttpMethod::Get, "https://x/y", 2000, None));
        assert!(req.headers.contains(&HttpHeader { name: "Accept".into(), value: "application/json".into() }));
        assert!(req.headers.contains(&HttpHeader { name: "User-Agent".into(), value: "test-agent".into() }));
    }

    #[tokio::test]
    async fn retries_server_errors_and_network_failures_then_succeeds() {
        let t = Scripted::new(vec![status(503), offline(), status(200)]);
        let body: Ok_ = Api::new(t.clone(), policy()).get_json("https://x".into()).await.unwrap();
        assert!(body.ok);
        assert_eq!(t.calls(), 3);
    }

    #[tokio::test]
    async fn gives_up_after_max_attempts() {
        let t = Scripted::new(vec![offline(), offline(), offline(), status(200)]);
        let err = Api::new(t.clone(), policy()).get_json::<Ok_>("https://x".into()).await.unwrap_err();
        assert!(matches!(err, CoreError::Network { .. }), "{err:?}");
        assert_eq!(t.calls(), 3);
    }

    #[tokio::test]
    async fn client_errors_are_not_retried() {
        let t = Scripted::new(vec![status(404), status(200)]);
        let err = Api::new(t.clone(), policy()).get_json::<Ok_>("https://x".into()).await.unwrap_err();
        assert!(matches!(err, CoreError::Http { status: 404, .. }), "{err:?}");
        assert_eq!(t.calls(), 1);
    }

    #[tokio::test]
    async fn non_idempotent_requests_are_not_retried() {
        let t = Scripted::new(vec![status(503), status(200)]);
        let err = Api::new(t.clone(), policy()).send(HttpMethod::Post, "https://x".into()).await.unwrap_err();
        assert!(matches!(err, CoreError::Http { status: 503, .. }));
        assert_eq!(t.calls(), 1);
    }

    #[tokio::test]
    async fn retry_after_is_honoured_up_to_max_delay() {
        let limited = HttpResponse {
            status: 429,
            headers: vec![HttpHeader { name: "retry-after".into(), value: "60".into() }],
            body: vec![],
        };
        let t = Scripted::new(vec![Ok(limited), status(200)]);
        let start = Instant::now();
        Api::new(t.clone(), policy()).get_json::<Ok_>("https://x".into()).await.unwrap();
        let waited = start.elapsed();
        // base_delay is 1 ms, so a wait near max_delay (100 ms) means the header was used, and capped.
        assert!(waited >= Duration::from_millis(90) && waited < Duration::from_secs(2), "{waited:?}");
    }

    #[tokio::test]
    async fn the_deadline_holds_even_if_the_transport_ignores_it() {
        let t = Arc::new(Scripted { outcomes: Mutex::new(VecDeque::new()), requests: Mutex::new(vec![]), hang: true });
        let p = HttpPolicy { timeout: Duration::from_millis(50), max_attempts: 2, ..policy() };
        let start = Instant::now();
        let err = Api::new(t.clone(), p).get_json::<Ok_>("https://x".into()).await.unwrap_err();
        assert!(matches!(err, CoreError::Timeout), "{err:?}");
        assert_eq!(t.calls(), 2, "a timeout is retried");
        assert!(start.elapsed() < Duration::from_secs(1));
    }
}
