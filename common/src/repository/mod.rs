//! Port of `dev.johnoreilly.common.repository.PeopleInSpaceRepository`.
//!
//! Kotlin                          | here
//! --------------------------------|-------------------------------------------
//! `MutableStateFlow`s + `combine` | one `watch` channel holding the sync state
//! `Flow` collected by the UI      | an observer callback + a [`Subscription`]
//! cancelling the collector        | `Subscription::cancel()` or dropping it
//! `flow { while(true) { delay } }`| a spawned task that sleeps between polls
//! `Dispatchers.Default` for SQL   | `run_blocking` (off the async workers)

use crate::error::CoreError;
use crate::remote::http::{Api, HttpPolicy, HttpTransport};
use crate::remote::{
    Assignment, AstroviewerApi, IssPosition, OrbitPoint, PeopleInSpaceApi, ASTROVIEWER_BASE_URL,
    ISS_POSITION_BASE_URL, PEOPLE_BASE_URL,
};
use crate::runtime;
use crate::viewmodel::{PersonListUiState, SyncState};
use db::{PeopleInSpaceDatabase, PersonRow};
use futures::future::{abortable, AbortHandle};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;

const POLL_INTERVAL: Duration = Duration::from_secs(10);

/// Pass as `db_path` to keep the people list in memory only (the JVM and web builds did).
pub const IN_MEMORY_DATABASE: &str = db::IN_MEMORY;

#[cfg_attr(feature = "ffi", uniffi::export(with_foreign))]
pub trait PersonListObserver: Send + Sync {
    fn on_state(&self, state: PersonListUiState);
}

#[cfg_attr(feature = "ffi", uniffi::export(with_foreign))]
pub trait IssPositionObserver: Send + Sync {
    fn on_position(&self, position: IssPosition);
}

/// Handle for a running observation. Cancelling it, or letting the platform release it,
/// stops the task, the way cancelling a Flow collector does.
#[cfg_attr(feature = "ffi", derive(uniffi::Object))]
pub struct Subscription {
    handle: Mutex<Option<AbortHandle>>,
}

#[cfg_attr(feature = "ffi", uniffi::export)]
impl Subscription {
    pub fn cancel(&self) {
        if let Some(handle) = self.handle.lock().unwrap().take() {
            handle.abort();
        }
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Subscription {
    /// Spawns `task` and returns the handle that cancels it.
    fn spawn(task: impl std::future::Future<Output = ()> + MaybeSend + 'static) -> Arc<Self> {
        let (task, handle) = abortable(task);
        runtime::spawn(async move {
            let _ = task.await;
        });
        Arc::new(Self { handle: Mutex::new(Some(handle)) })
    }
}

/// `Send` where tasks can move between threads; nothing in the single-threaded browser.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) trait MaybeSend: Send {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send> MaybeSend for T {}
#[cfg(target_arch = "wasm32")]
pub(crate) trait MaybeSend {}
#[cfg(target_arch = "wasm32")]
impl<T> MaybeSend for T {}

pub(crate) struct Config {
    pub poll_interval: Duration,
    pub people_base_url: String,
    pub iss_position_base_url: String,
    pub astroviewer_base_url: String,
    pub http: HttpPolicy,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            poll_interval: POLL_INTERVAL,
            people_base_url: PEOPLE_BASE_URL.into(),
            iss_position_base_url: ISS_POSITION_BASE_URL.into(),
            astroviewer_base_url: ASTROVIEWER_BASE_URL.into(),
            http: HttpPolicy::default(),
        }
    }
}

#[cfg_attr(feature = "ffi", derive(uniffi::Object))]
pub struct PeopleInSpaceRepository {
    people_api: Arc<PeopleInSpaceApi>,
    astroviewer_api: AstroviewerApi,
    db: Arc<Mutex<PeopleInSpaceDatabase>>,
    state: watch::Sender<SyncState>,
    poll_interval: Duration,
}

#[cfg_attr(feature = "ffi", uniffi::export(async_runtime = "tokio"))]
impl PeopleInSpaceRepository {
    /// Opens (or creates) the database at `db_path` and starts the first sync in the
    /// background, as the Kotlin repository's `init` block did. `db::IN_MEMORY` keeps the
    /// list in memory only.
    #[cfg_attr(feature = "ffi", uniffi::constructor)]
    pub fn new(db_path: String, transport: Arc<dyn HttpTransport>) -> Result<Arc<Self>, CoreError> {
        Self::with_config(&db_path, transport, Config::default())
    }

    /// Current list state, for a first frame before any callback arrives.
    pub fn person_list_ui_state(&self) -> PersonListUiState {
        self.state.borrow().ui_state()
    }

    /// The people cached in the database (`fetchPeopleAsFlow().first()` in Kotlin).
    pub fn people(&self) -> Vec<Assignment> {
        self.state.borrow().people.clone()
    }

    /// Calls `observer` with the current state at once, then on every change.
    pub fn observe_person_list(&self, observer: Arc<dyn PersonListObserver>) -> Arc<Subscription> {
        let mut rx = self.state.subscribe();
        Subscription::spawn(async move {
            let mut last = None;
            loop {
                let state = rx.borrow_and_update().ui_state();
                if last.as_ref() != Some(&state) {
                    observer.on_state(state.clone());
                    last = Some(state);
                }
                if rx.changed().await.is_err() {
                    break;
                }
            }
        })
    }

    /// Polls the ISS position until the subscription is cancelled. Failed polls are
    /// skipped, as in the Kotlin `pollISSPosition()`.
    pub fn observe_iss_position(&self, observer: Arc<dyn IssPositionObserver>) -> Arc<Subscription> {
        let api = self.people_api.clone();
        let interval = self.poll_interval;
        Subscription::spawn(async move {
            loop {
                if let Ok(position) = api.fetch_iss_position().await {
                    observer.on_position(position);
                }
                runtime::sleep(interval).await;
            }
        })
    }

    /// `fetchAndStorePeople()`: fetches the people list and replaces the cached rows.
    pub async fn refresh(&self) {
        self.state.send_modify(|s| {
            s.loading = true;
            s.error = None;
        });
        // The Kotlin version cleared `loading` in a `finally`. Here the platform can drop this
        // future mid-flight (a cancelled coroutine or Task), so a guard clears it on drop too.
        let _loading = LoadingGuard(&self.state);
        let result = self.fetch_and_store_people().await;
        self.state.send_modify(|s| match result {
            Ok(people) => s.people = people,
            Err(e) => s.error = Some(e.to_string()),
        });
    }

    pub async fn fetch_iss_position(&self) -> Result<IssPosition, CoreError> {
        self.people_api.fetch_iss_position().await
    }

    pub async fn fetch_iss_future_positions(&self) -> Result<Vec<OrbitPoint>, CoreError> {
        self.astroviewer_api.fetch_iss_future_positions().await
    }
}

/// For Rust callers (desktop, web) that have no coroutine scope of their own.
impl PeopleInSpaceRepository {
    /// Starts [`refresh`](Self::refresh) in the background.
    pub fn refresh_in_background(self: &Arc<Self>) {
        let this = self.clone();
        runtime::spawn(async move { this.refresh().await });
    }
}

/// Clears `loading` when dropped, whether `refresh()` finished or was cancelled.
struct LoadingGuard<'a>(&'a watch::Sender<SyncState>);

impl Drop for LoadingGuard<'_> {
    fn drop(&mut self) {
        self.0.send_modify(|s| s.loading = false);
    }
}

impl PeopleInSpaceRepository {
    pub(crate) fn with_config(
        db_path: &str,
        transport: Arc<dyn HttpTransport>,
        config: Config,
    ) -> Result<Arc<Self>, CoreError> {
        let db = PeopleInSpaceDatabase::open(db_path)?;
        let cached = db.select_all()?.into_iter().map(Assignment::from).collect();
        let (state, _) = watch::channel(SyncState { people: cached, ..Default::default() });
        let api = Api::new(transport, config.http);
        let repository = Arc::new(Self {
            people_api: Arc::new(PeopleInSpaceApi::with(
                api.clone(),
                &config.people_base_url,
                &config.iss_position_base_url,
            )),
            astroviewer_api: AstroviewerApi::with(api, &config.astroviewer_base_url),
            db: Arc::new(Mutex::new(db)),
            state,
            poll_interval: config.poll_interval,
        });

        let initial = repository.clone();
        runtime::spawn(async move {
            initial.refresh().await;
            initial.state.send_modify(|s| s.initial_sync_completed = true);
        });
        Ok(repository)
    }

    /// Writes the fetched list and reads it back, so the database stays the source of truth.
    async fn fetch_and_store_people(&self) -> Result<Vec<Assignment>, CoreError> {
        let result = self.people_api.fetch_people().await?;
        let rows: Vec<PersonRow> = result.people.into_iter().map(PersonRow::from).collect();
        let db = self.db.clone();
        let rows = runtime::run_blocking(move || {
            let mut db = db.lock().unwrap();
            db.replace_all(&rows)?;
            db.select_all()
        })
        .await?;
        Ok(rows.into_iter().map(Assignment::from).collect())
    }
}

impl From<PersonRow> for Assignment {
    fn from(row: PersonRow) -> Self {
        Self {
            name: row.name,
            craft: row.craft,
            person_image_url: row.person_image_url,
            person_bio: row.person_bio.map(|b| unescape_line_breaks(&b)),
            nationality: row.nationality,
        }
    }
}

impl From<Assignment> for PersonRow {
    fn from(a: Assignment) -> Self {
        Self {
            name: a.name,
            craft: a.craft,
            person_image_url: a.person_image_url,
            person_bio: a.person_bio,
            nationality: a.nationality,
        }
    }
}

/// Some upstream biographies contain literal `\r\n` sequences rather than line breaks.
fn unescape_line_breaks(s: &str) -> String {
    s.replace("\\r\\n", "\n").replace("\\n", "\n")
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
