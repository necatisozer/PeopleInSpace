use super::*;
use crate::remote::http::{HttpPolicy, HttpRequest, HttpResponse, HttpTransport};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const ASTROS: &str = r#"{"message":"success","number":2,"people":[
  {"craft":"ISS","name":"Ada","personImageUrl":"https://x/a.jpg","personBio":"Line one\\r\\nLine two","nationality":"UK"},
  {"craft":"Tiangong","name":"Bo"}
]}"#;

/// Answers by URL suffix; `None` means the request fails as a network error.
struct FakeHttp {
    astros: Mutex<Option<&'static str>>,
    iss_calls: AtomicUsize,
}

impl FakeHttp {
    fn new(astros: Option<&'static str>) -> Arc<Self> {
        Arc::new(Self { astros: Mutex::new(astros), iss_calls: AtomicUsize::new(0) })
    }
}

#[async_trait::async_trait]
impl HttpTransport for FakeHttp {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, CoreError> {
        let url = request.url;
        let body = if url.ends_with("/astros.json") {
            // Slow enough that observers see the in-flight (refreshing) state.
            tokio::time::sleep(Duration::from_millis(30)).await;
            *self.astros.lock().unwrap()
        } else if url.ends_with("/v1/satellites/25544") {
            self.iss_calls.fetch_add(1, Ordering::SeqCst);
            Some(r#"{"name":"iss","id":25544,"latitude":12.5,"longitude":-45.25,"altitude":420.1}"#)
        } else if url.contains("orbit.php") {
            Some(r#"{"sat":25544,"tRef":1,"orbitData":[{"t":1,"lt":1.5,"ln":2.5},{"t":2,"lt":3.0,"ln":4.0,"h":400.0,"v":7.6,"s":false}]}"#)
        } else {
            None
        };
        match body {
            Some(b) => Ok(HttpResponse { status: 200, headers: vec![], body: b.as_bytes().to_vec() }),
            None => Err(CoreError::Network { reason: format!("offline: {url}") }),
        }
    }
}

struct Recorder<T>(Mutex<Vec<T>>);

impl PersonListObserver for Recorder<PersonListUiState> {
    fn on_state(&self, state: PersonListUiState) {
        self.0.lock().unwrap().push(state);
    }
}

impl IssPositionObserver for Recorder<IssPosition> {
    fn on_position(&self, position: IssPosition) {
        self.0.lock().unwrap().push(position);
    }
}

fn config(poll_ms: u64) -> Config {
    Config {
        poll_interval: Duration::from_millis(poll_ms),
        people_base_url: "https://people".into(),
        iss_position_base_url: "https://iss".into(),
        astroviewer_base_url: "https://astro".into(),
        http: HttpPolicy {
            timeout: Duration::from_secs(2),
            max_attempts: 2,
            base_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(5),
            user_agent: "test".into(),
        },
    }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(5), "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn last_state(rec: &Recorder<PersonListUiState>) -> Option<PersonListUiState> {
    rec.0.lock().unwrap().last().cloned()
}

#[test]
fn first_sync_stores_people_and_reports_success() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("people.db");
    let core = PeopleInSpaceRepository::with_config(path.to_str().unwrap(), FakeHttp::new(Some(ASTROS)), config(1000)).unwrap();
    let rec = Arc::new(Recorder(Mutex::new(vec![])));
    let _sub = core.observe_person_list(rec.clone());

    wait_until("success", || matches!(last_state(&rec), Some(PersonListUiState::Success { refreshing: false, .. })));
    let Some(PersonListUiState::Success { result, .. }) = last_state(&rec) else { unreachable!() };
    assert_eq!(result.len(), 2);
    let ada = result.iter().find(|p| p.name == "Ada").unwrap();
    assert_eq!(ada.person_bio.as_deref(), Some("Line one\nLine two"), "bio line breaks are unescaped");
    let bo = result.iter().find(|p| p.name == "Bo").unwrap();
    assert_eq!((bo.person_image_url.as_deref(), bo.nationality.as_str()), (None, ""), "missing fields get defaults");

    // The rows survive a restart: a new core on the same file starts from the cache, offline.
    drop(_sub);
    let reopened = PeopleInSpaceRepository::with_config(path.to_str().unwrap(), FakeHttp::new(None), config(1000)).unwrap();
    assert_eq!(reopened.people().len(), 2);
}

#[test]
fn failure_with_empty_cache_is_an_error() {
    let core = PeopleInSpaceRepository::with_config(":memory:", FakeHttp::new(None), config(1000)).unwrap();
    let rec = Arc::new(Recorder(Mutex::new(vec![])));
    let _sub = core.observe_person_list(rec.clone());
    wait_until("error", || matches!(last_state(&rec), Some(PersonListUiState::Error { .. })));
    assert_eq!(rec.0.lock().unwrap().first(), Some(&PersonListUiState::Loading));
}

#[test]
fn failed_refresh_keeps_the_cached_list() {
    let http = FakeHttp::new(Some(ASTROS));
    let core = PeopleInSpaceRepository::with_config(":memory:", http.clone(), config(1000)).unwrap();
    let rec = Arc::new(Recorder(Mutex::new(vec![])));
    let _sub = core.observe_person_list(rec.clone());
    wait_until("success", || matches!(last_state(&rec), Some(PersonListUiState::Success { refreshing: false, .. })));

    *http.astros.lock().unwrap() = None;
    runtime::runtime().block_on(core.refresh());
    wait_until("settled", || matches!(last_state(&rec), Some(PersonListUiState::Success { refreshing: false, .. })));
    let states = rec.0.lock().unwrap().clone();
    assert!(
        states.iter().any(|s| matches!(s, PersonListUiState::Success { refreshing: true, .. })),
        "a refresh after the first sync shows refreshing: {states:?}"
    );
    assert!(matches!(last_state(&rec), Some(PersonListUiState::Success { result, .. }) if result.len() == 2));
}

#[test]
fn ui_state_rules_match_ui_state_flows_kt() {
    let person = Assignment {
        craft: "ISS".into(),
        name: "Ada".into(),
        person_image_url: None,
        person_bio: None,
        nationality: String::new(),
    };
    let s = |people: Vec<Assignment>, initial, loading, error: Option<&str>| SyncState {
        people,
        initial_sync_completed: initial,
        loading,
        error: error.map(String::from),
    };
    assert_eq!(s(vec![], false, true, None).ui_state(), PersonListUiState::Loading);
    assert_eq!(s(vec![], true, false, Some("x")).ui_state(), PersonListUiState::Error { message: "x".into() });
    assert_eq!(s(vec![], true, false, None).ui_state(), PersonListUiState::Success { result: vec![], refreshing: false });
    // Loading during the first sync with a cached list is not "refreshing" (initial sync not done yet).
    assert_eq!(
        s(vec![person.clone()], false, true, None).ui_state(),
        PersonListUiState::Success { result: vec![person.clone()], refreshing: false }
    );
    assert_eq!(
        s(vec![person.clone()], true, true, Some("x")).ui_state(),
        PersonListUiState::Success { result: vec![person], refreshing: true }
    );
}

#[test]
fn iss_polling_stops_when_the_subscription_is_cancelled() {
    let http = FakeHttp::new(Some(ASTROS));
    let core = PeopleInSpaceRepository::with_config(":memory:", http.clone(), config(20)).unwrap();
    let rec = Arc::new(Recorder(Mutex::new(vec![])));
    let sub = core.observe_iss_position(rec.clone());

    wait_until("three polls", || rec.0.lock().unwrap().len() >= 3);
    assert_eq!(rec.0.lock().unwrap()[0], IssPosition { latitude: 12.5, longitude: -45.25 });

    sub.cancel();
    std::thread::sleep(Duration::from_millis(30));
    let after_cancel = http.iss_calls.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(http.iss_calls.load(Ordering::SeqCst), after_cancel, "no requests after cancel");
}

#[test]
fn dropping_the_subscription_also_stops_polling() {
    let http = FakeHttp::new(Some(ASTROS));
    let core = PeopleInSpaceRepository::with_config(":memory:", http.clone(), config(20)).unwrap();
    let rec = Arc::new(Recorder(Mutex::new(vec![])));
    let sub = core.observe_iss_position(rec.clone());
    wait_until("a poll", || !rec.0.lock().unwrap().is_empty());
    drop(sub);
    std::thread::sleep(Duration::from_millis(30));
    let after_drop = http.iss_calls.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(http.iss_calls.load(Ordering::SeqCst), after_drop);
}

#[test]
fn orbit_points_decode_with_defaults() {
    let core = PeopleInSpaceRepository::with_config(":memory:", FakeHttp::new(Some(ASTROS)), config(1000)).unwrap();
    let points = runtime::runtime().block_on(core.fetch_iss_future_positions()).unwrap();
    assert_eq!(points.len(), 2);
    assert!(points[0].h.is_nan() && points[0].s);
    assert_eq!((points[1].h, points[1].s), (400.0, false));
}

#[test]
fn a_refresh_dropped_mid_flight_does_not_leave_the_list_refreshing() {
    let core = PeopleInSpaceRepository::with_config(":memory:", FakeHttp::new(Some(ASTROS)), config(1000)).unwrap();
    let rec = Arc::new(Recorder(Mutex::new(vec![])));
    let _sub = core.observe_person_list(rec.clone());
    wait_until("success", || matches!(last_state(&rec), Some(PersonListUiState::Success { refreshing: false, .. })));

    // The platform cancels the call (e.g. viewModelScope is cleared) while the request is in flight.
    let timed_out = runtime::runtime().block_on(async { tokio::time::timeout(Duration::from_millis(5), core.refresh()).await });
    assert!(timed_out.is_err(), "refresh should still be in flight after 5 ms");

    wait_until("refreshing to clear", || matches!(last_state(&rec), Some(PersonListUiState::Success { refreshing: false, .. })));
}

/// Answers every request at once with the same body (no network, no delay).
struct InstantHttp(Vec<u8>);

#[async_trait::async_trait]
impl HttpTransport for InstantHttp {
    async fn send(&self, _request: HttpRequest) -> Result<HttpResponse, CoreError> {
        Ok(HttpResponse { status: 200, headers: vec![], body: self.0.clone() })
    }
}

/// Times `refresh()` and its parts in Rust alone, for comparison with the Kotlin benchmark
/// (benchmark/AsyncBreakdownBenchmark.kt). Run on a device:
/// `cargo test -p common --release -- --ignored refresh_timing --nocapture`.
#[test]
#[ignore]
fn refresh_timing() {
    let people: Vec<String> =
        (1..=10).map(|i| format!(r#"{{"craft":"ISS","name":"Person {i}"}}"#)).collect();
    let body = format!(r#"{{"message":"success","number":10,"people":[{}]}}"#, people.join(",")).into_bytes();
    let core = PeopleInSpaceRepository::with_config(":memory:", Arc::new(InstantHttp(body)), config(60_000)).unwrap();
    let rt = runtime::runtime();
    rt.block_on(core.refresh());
    assert_eq!(core.people().len(), 10);

    let median = |mut samples: Vec<u128>| {
        samples.sort_unstable();
        samples[samples.len() / 2]
    };
    let time = |label: &str, f: &mut dyn FnMut()| {
        for _ in 0..50 {
            f();
        }
        let samples = (0..500)
            .map(|_| {
                let start = Instant::now();
                f();
                start.elapsed().as_nanos()
            })
            .collect();
        println!("{label:28} median {:>9} ns", median(samples));
    };
    time("block_on(empty)", &mut || rt.block_on(async {}));
    time("fetch_people (10)", &mut || {
        rt.block_on(core.people_api.fetch_people()).unwrap();
    });
    time("run_blocking(no-op)", &mut || rt.block_on(runtime::run_blocking(|| ())));
    time("db replace_all + select_all", &mut || {
        let rows = core.db.lock().unwrap().select_all().unwrap();
        let mut db = core.db.lock().unwrap();
        db.replace_all(&rows).unwrap();
        db.select_all().unwrap();
    });
    time("refresh (10)", &mut || rt.block_on(core.refresh()));
}
