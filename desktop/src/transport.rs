//! The HTTP transport on desktop. On phones the platform's own stack (OkHttp, URLSession)
//! moves the bytes; a desktop Rust app has no such layer, so reqwest does. As on the phones,
//! it only moves bytes: headers, the deadline, retries and decoding stay in `common`.

use common::{CoreError, HttpHeader, HttpMethod, HttpRequest, HttpResponse, HttpTransport};
use std::time::Duration;

pub struct ReqwestTransport {
    client: reqwest::Client,
}

impl ReqwestTransport {
    pub fn new() -> Self {
        Self { client: reqwest::Client::new() }
    }
}

#[async_trait::async_trait]
impl HttpTransport for ReqwestTransport {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, CoreError> {
        let method = match request.method {
            HttpMethod::Get => reqwest::Method::GET,
            HttpMethod::Post => reqwest::Method::POST,
            HttpMethod::Put => reqwest::Method::PUT,
            HttpMethod::Delete => reqwest::Method::DELETE,
        };
        let mut builder = self
            .client
            .request(method, &request.url)
            .timeout(Duration::from_millis(request.timeout_ms));
        for header in request.headers {
            builder = builder.header(header.name, header.value);
        }
        if let Some(body) = request.body {
            builder = builder.body(body);
        }
        let network = |e: reqwest::Error| CoreError::Network { reason: e.to_string() };
        let response = builder.send().await.map_err(network)?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                Some(HttpHeader { name: name.to_string(), value: value.to_str().ok()?.to_owned() })
            })
            .collect();
        let body = response.bytes().await.map_err(network)?.to_vec();
        Ok(HttpResponse { status, headers, body })
    }
}
