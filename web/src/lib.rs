//! `common` for the browser: the replacement of the Kotlin/Wasm build of the KMP `common`
//! module that `compose-web` used. The page (www/app.ts) draws the UI; this crate gives it
//! the shared repository, with the browser's own `fetch` as the HTTP transport.
#![cfg(target_arch = "wasm32")]

use common::{
    CoreError, HttpHeader, HttpMethod, HttpRequest, HttpResponse, HttpTransport, PeopleInSpaceRepository,
    PersonListObserver, PersonListUiState, Subscription, IN_MEMORY_DATABASE,
};
use std::sync::Arc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

/// The browser's fetch. Like OkHttp and URLSession on the phones it only moves bytes:
/// headers, the deadline, retries and decoding stay in `common`.
struct FetchTransport;

#[async_trait::async_trait(?Send)]
impl HttpTransport for FetchTransport {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, CoreError> {
        let network = |e: JsValue| CoreError::Network { reason: format!("{e:?}") };
        let init = web_sys::RequestInit::new();
        init.set_method(match request.method {
            HttpMethod::Get => "GET",
            HttpMethod::Post => "POST",
            HttpMethod::Put => "PUT",
            HttpMethod::Delete => "DELETE",
        });
        let headers = web_sys::Headers::new().map_err(network)?;
        for HttpHeader { name, value } in &request.headers {
            // Browsers set the User-Agent themselves and refuse to let pages change it.
            if !name.eq_ignore_ascii_case("user-agent") {
                headers.append(name, value).map_err(network)?;
            }
        }
        init.set_headers(&headers);
        if let Some(body) = &request.body {
            init.set_body(&js_sys::Uint8Array::from(body.as_slice()));
        }
        init.set_signal(Some(&web_sys::AbortSignal::timeout_with_u32(request.timeout_ms as u32)));

        let window = web_sys::window().ok_or_else(|| CoreError::Network { reason: "no window".into() })?;
        let response: web_sys::Response = JsFuture::from(window.fetch_with_str_and_init(&request.url, &init))
            .await
            .map_err(network)?
            .unchecked_into();
        let mut response_headers = Vec::new();
        if let Ok(Some(entries)) = js_sys::try_iter(&response.headers()) {
            for entry in entries.flatten() {
                let pair: js_sys::Array = entry.unchecked_into();
                if let (Some(name), Some(value)) = (pair.get(0).as_string(), pair.get(1).as_string()) {
                    response_headers.push(HttpHeader { name, value });
                }
            }
        }
        let body = JsFuture::from(response.array_buffer().map_err(network)?).await.map_err(network)?;
        Ok(HttpResponse {
            status: response.status(),
            headers: response_headers,
            body: js_sys::Uint8Array::new(&body).to_vec(),
        })
    }
}

/// Hands each list state to a JS callback.
struct JsListObserver(js_sys::Function);

// SAFETY: wasm32-unknown-unknown without threads runs everything on the page's one thread,
// so the JS function never actually crosses threads.
unsafe impl Send for JsListObserver {}
unsafe impl Sync for JsListObserver {}

impl PersonListObserver for JsListObserver {
    fn on_state(&self, state: PersonListUiState) {
        if let Ok(value) = serde_wasm_bindgen::to_value(&state) {
            let _ = self.0.call1(&JsValue::NULL, &value);
        }
    }
}

/// What `initKoin()` + `PeopleInSpaceRepositoryInterface` gave compose-web.
#[wasm_bindgen]
pub struct PeopleInSpace {
    repository: Arc<PeopleInSpaceRepository>,
}

#[wasm_bindgen]
impl PeopleInSpace {
    /// Keeps the list in memory, as the web build did with SQLDelight's sql.js worker.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<PeopleInSpace, JsError> {
        let repository = PeopleInSpaceRepository::new(IN_MEMORY_DATABASE.into(), Arc::new(FetchTransport))
            .map_err(|e| JsError::new(&e.to_string()))?;
        Ok(Self { repository })
    }

    /// Calls `callback` with the list state now and on every change:
    /// `{type: "loading"} | {type: "error", message} | {type: "success", result, refreshing}`.
    #[wasm_bindgen(js_name = observePersonList)]
    pub fn observe_person_list(&self, callback: js_sys::Function) -> WebSubscription {
        WebSubscription(self.repository.observe_person_list(Arc::new(JsListObserver(callback))))
    }

    pub fn refresh(&self) {
        self.repository.refresh_in_background();
    }
}

#[wasm_bindgen]
pub struct WebSubscription(Arc<Subscription>);

#[wasm_bindgen]
impl WebSubscription {
    pub fn cancel(&self) {
        self.0.cancel();
    }
}
