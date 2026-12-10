//! Shared logic of PeopleInSpace: the Rust replacement of the KMP `common` module.
//!
//! The modules follow the Kotlin packages they replace:
//! - [`remote`]: `PeopleInSpaceApi`, `AstroviewerApi`, the models and the HTTP layer (was Ktor)
//! - [`repository`]: `PeopleInSpaceRepository` (was coroutines + Flow over SQLDelight)
//! - [`viewmodel`]: the UI states and their rules (`UiState.kt`, `UiStateFlows.kt`)
//! - [`util`]: `Formatting.kt`
//!
//! The People table lives in the `db` crate, as it lived in the `db` module.
//! What stays on each platform: the HTTP transport, view models and UI.

pub mod error;
pub mod remote;
pub mod repository;
mod runtime;
pub mod util;
pub mod viewmodel;

pub use error::CoreError;
pub use remote::http::{HttpHeader, HttpMethod, HttpRequest, HttpResponse, HttpTransport};
pub use remote::{AstroResult, AstroviewerApi, Assignment, IssPosition, OrbitPoint, PeopleInSpaceApi};
pub use repository::{IN_MEMORY_DATABASE, IssPositionObserver, PeopleInSpaceRepository, PersonListObserver, Subscription};
pub use viewmodel::{IssPositionUiState, PersonListUiState};

#[cfg(feature = "ffi")]
uniffi::setup_scaffolding!("peopleinspace");
