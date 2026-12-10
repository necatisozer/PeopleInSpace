//! Where async work runs. Native targets use one app-lifetime tokio runtime (like an
//! app-lifetime CoroutineScope); the browser has one thread and its own event loop, so the
//! web build spawns onto it with `spawn_local` and sleeps with browser timers.

use std::future::Future;
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::*;
    use std::sync::OnceLock;
    use tokio::runtime::{Builder, Runtime};

    pub(crate) fn runtime() -> &'static Runtime {
        static RUNTIME: OnceLock<Runtime> = OnceLock::new();
        RUNTIME.get_or_init(|| {
            // Two workers are plenty: the work here is waiting on the network.
            Builder::new_multi_thread()
                .worker_threads(2)
                .thread_name("peopleinspace-common")
                .enable_all()
                .build()
                .expect("failed to start the tokio runtime")
        })
    }

    pub(crate) fn spawn(future: impl Future<Output = ()> + Send + 'static) {
        runtime().spawn(future);
    }

    pub(crate) async fn sleep(duration: Duration) {
        // Register on our runtime's timer, so whichever executor polls this future can sleep.
        let sleep = {
            let _guard = runtime().enter();
            tokio::time::sleep(duration)
        };
        sleep.await
    }

    /// SQLite calls block, so they run off the async workers (Dispatchers.IO in Kotlin).
    pub(crate) async fn run_blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
        runtime().spawn_blocking(work).await.expect("database task panicked")
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::*;

    pub(crate) fn spawn(future: impl Future<Output = ()> + 'static) {
        wasm_bindgen_futures::spawn_local(future);
    }

    pub(crate) async fn sleep(duration: Duration) {
        gloo_timers::future::sleep(duration).await
    }

    /// One thread in the browser: the in-memory database is fast, so run it in place.
    pub(crate) async fn run_blocking<T>(work: impl FnOnce() -> T) -> T {
        work()
    }
}

pub(crate) use imp::*;

/// `None` if `future` does not finish within `duration`; dropping it cancels the work.
pub(crate) async fn timeout<T>(duration: Duration, future: impl Future<Output = T>) -> Option<T> {
    use futures::future::{select, Either};
    let future = std::pin::pin!(future);
    let deadline = std::pin::pin!(sleep(duration));
    match select(future, deadline).await {
        Either::Left((value, _)) => Some(value),
        Either::Right(_) => None,
    }
}
