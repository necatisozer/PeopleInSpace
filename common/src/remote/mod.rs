//! Port of `dev.johnoreilly.common.remote`: the models and the two API clients.

pub mod http;

use crate::error::CoreError;
use http::{Api, HttpPolicy, HttpTransport};
use serde::Deserialize;
use std::sync::Arc;

pub(crate) const PEOPLE_BASE_URL: &str = "https://people-in-space-proxy.ew.r.appspot.com";
pub(crate) const ISS_POSITION_BASE_URL: &str = "https://api.wheretheiss.at";
pub(crate) const ASTROVIEWER_BASE_URL: &str = "https://www.astroviewer.net/iss/ws";

/// One person currently in space.
#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[serde(rename_all = "camelCase")]
pub struct Assignment {
    pub craft: String,
    pub name: String,
    #[serde(default)]
    #[cfg_attr(feature = "ffi", uniffi(default))]
    pub person_image_url: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "ffi", uniffi(default))]
    pub person_bio: Option<String>,
    #[serde(default)]
    // An explicit "" rather than the natural default: uniffi-bindgen-cs writes the natural one
    // as `string.Empty`, which C# rejects as a default parameter value.
    #[cfg_attr(feature = "ffi", uniffi(default = ""))]
    pub nationality: String,
}

/// The `astros.json` document: what the proxy serves and the apps read.
#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
pub struct AstroResult {
    pub message: String,
    pub number: i32,
    pub people: Vec<Assignment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, serde::Serialize)]
#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
pub struct IssPosition {
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
pub struct OrbitPoint {
    pub t: i64,
    pub lt: f64,
    pub ln: f64,
    #[serde(default = "nan")]
    pub h: f32,
    #[serde(default = "nan")]
    pub v: f32,
    #[serde(default = "yes")]
    #[cfg_attr(feature = "ffi", uniffi(default = true))]
    pub s: bool,
}

fn nan() -> f32 {
    f32::NAN
}
fn yes() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OrbitResult {
    orbit_data: Vec<OrbitPoint>,
}

/// Port of `PeopleInSpaceApi`: the people list from the proxy and the live ISS position.
#[cfg_attr(feature = "ffi", derive(uniffi::Object))]
pub struct PeopleInSpaceApi {
    api: Api,
    base_url: String,
    iss_position_base_url: String,
}

#[cfg_attr(feature = "ffi", uniffi::export(async_runtime = "tokio"))]
impl PeopleInSpaceApi {
    #[cfg_attr(feature = "ffi", uniffi::constructor)]
    pub fn new(transport: Arc<dyn HttpTransport>) -> Arc<Self> {
        Arc::new(Self::with(Api::new(transport, HttpPolicy::default()), PEOPLE_BASE_URL, ISS_POSITION_BASE_URL))
    }

    pub async fn fetch_people(&self) -> Result<AstroResult, CoreError> {
        self.api.get_json(format!("{}/astros.json", self.base_url)).await
    }

    pub async fn fetch_iss_position(&self) -> Result<IssPosition, CoreError> {
        self.api.get_json(format!("{}/v1/satellites/25544", self.iss_position_base_url)).await
    }
}

impl PeopleInSpaceApi {
    pub(crate) fn with(api: Api, base_url: &str, iss_position_base_url: &str) -> Self {
        Self { api, base_url: base_url.into(), iss_position_base_url: iss_position_base_url.into() }
    }
}

/// Port of `AstroviewerApi`: predicted ISS positions for the orbit drawn by the widgets.
#[cfg_attr(feature = "ffi", derive(uniffi::Object))]
pub struct AstroviewerApi {
    api: Api,
    base_url: String,
}

#[cfg_attr(feature = "ffi", uniffi::export(async_runtime = "tokio"))]
impl AstroviewerApi {
    #[cfg_attr(feature = "ffi", uniffi::constructor)]
    pub fn new(transport: Arc<dyn HttpTransport>) -> Arc<Self> {
        Arc::new(Self::with(Api::new(transport, HttpPolicy::default()), ASTROVIEWER_BASE_URL))
    }

    pub async fn fetch_iss_future_positions(&self) -> Result<Vec<OrbitPoint>, CoreError> {
        let url = format!("{}/orbit.php?sat=25544", self.base_url);
        Ok(self.api.get_json::<OrbitResult>(url).await?.orbit_data)
    }
}

impl AstroviewerApi {
    pub(crate) fn with(api: Api, base_url: &str) -> Self {
        Self { api, base_url: base_url.into() }
    }
}
