//! Platform abstraction for running framework-owned asynchronous work.

#[cfg(not(target_arch = "wasm32"))]
pub fn run<F>(future: F)
where
    F: std::future::Future<Output = ()>,
{
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("failed to build Snow UI async runtime")
        .block_on(future);
}

#[cfg(target_arch = "wasm32")]
pub fn run<F>(future: F)
where
    F: std::future::Future<Output = ()> + 'static,
{
    let app = crate::AppContext::current();
    wasm_bindgen_futures::spawn_local(async move { app.scope(future).await });
}

use futures::{FutureExt, StreamExt, future::LocalBoxFuture};
use std::collections::HashMap;
use tokio::sync::mpsc;

const QUEUE_CAPACITY: usize = 256;
const MAX_ACTIVE: usize = 32;
type Job = Box<dyn FnOnce() -> LocalBoxFuture<'static, ()> + Send>;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(crate) enum Source {
    Button(crate::WidgetId),
    Form(crate::WidgetId),
    Handler(usize),
}

pub(crate) struct Budget {
    pub limit: usize,
    pub rejected: u64,
    pending: HashMap<Source, usize>,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            limit: 8,
            rejected: 0,
            pending: HashMap::new(),
        }
    }
}

// Counts queued jobs, suspended futures and waiters on a handler's mutex.
// A permit follows its job through cancellation and panic unwinding.
struct Permit {
    app: crate::AppContext,
    source: Source,
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut budget = self.app.0.budget.lock().unwrap();
        let pending = budget.pending.get_mut(&self.source).unwrap();
        *pending -= 1;
        if *pending == 0 {
            budget.pending.remove(&self.source);
        }
    }
}

pub(crate) struct Callback {
    slot: mpsc::OwnedPermit<Job>,
    permit: Permit,
}

impl Callback {
    /// Reserve before taking a form snapshot or cloning a message payload.
    pub fn reserve(source: Source) -> Option<Self> {
        let app = crate::AppContext::current();
        let mut budget = app.0.budget.lock().unwrap();
        let count = budget.pending.get(&source).copied().unwrap_or(0);
        let slot = if count < budget.limit {
            worker().try_reserve_owned().ok()
        } else {
            None
        };
        let Some(slot) = slot else {
            budget.rejected = budget.rejected.saturating_add(1);
            let rejected = budget.rejected;
            drop(budget);
            if rejected.is_power_of_two() {
                tracing::warn!(
                    rejected,
                    "callback capacity reached, dropping newest callback"
                );
            }
            return None;
        };
        budget.pending.insert(source, count + 1);
        drop(budget);
        Some(Self {
            slot,
            permit: Permit { app, source },
        })
    }

    /// Move the factory before constructing a potentially non-Send future.
    pub fn spawn<F, Fut>(self, start: F)
    where
        F: FnOnce() -> Fut + Send + 'static,
        Fut: std::future::Future<Output = ()> + 'static,
    {
        let permit = self.permit;
        self.slot.send(Box::new(move || {
            Box::pin(async move {
                permit
                    .app
                    .scope(async move {
                        start().await;
                        crate::request_render_refresh_for_active_window();
                    })
                    .await;
                drop(permit);
            })
        }));
    }
}

async fn drive(mut jobs: mpsc::Receiver<Job>) {
    futures::stream::poll_fn(|cx| jobs.poll_recv(cx))
        .for_each_concurrent(MAX_ACTIVE, |job| async move {
            let task = std::panic::AssertUnwindSafe(async move { job().await });
            if task.catch_unwind().await.is_err() {
                tracing::error!("UI callback panicked");
            }
        })
        .await;
}

#[cfg(not(target_arch = "wasm32"))]
fn worker() -> mpsc::Sender<Job> {
    static WORKER: std::sync::OnceLock<mpsc::Sender<Job>> = std::sync::OnceLock::new();
    WORKER
        .get_or_init(|| {
            let (sender, jobs) = mpsc::channel(QUEUE_CAPACITY);
            std::thread::Builder::new()
                .name("snow-ui-callbacks".into())
                .spawn(move || run(drive(jobs)))
                .expect("failed to start Snow UI callback worker");
            sender
        })
        .clone()
}

#[cfg(target_arch = "wasm32")]
fn worker() -> mpsc::Sender<Job> {
    thread_local! {
        static WORKER: mpsc::Sender<Job> = {
            let (sender, jobs) = mpsc::channel(QUEUE_CAPACITY);
            wasm_bindgen_futures::spawn_local(drive(jobs));
            sender
        };
    }
    WORKER.with(Clone::clone)
}

/// Dropping this handle cancels future ticks. A callback already running can finish.
#[must_use = "keep the handle alive for as long as the timer should run"]
#[derive(Debug)]
pub struct Interval {
    #[cfg(not(target_arch = "wasm32"))]
    _cancel: std::sync::mpsc::Sender<()>,
    #[cfg(target_arch = "wasm32")]
    _cancel: futures::channel::oneshot::Sender<()>,
}

#[cfg(not(target_arch = "wasm32"))]
pub fn interval<F: Fn() + Send + 'static>(duration: std::time::Duration, callback: F) -> Interval {
    let app = crate::AppContext::current();
    let (cancel, receiver) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("snow-ui-interval-timer".to_string())
        .spawn(move || {
            while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
                receiver.recv_timeout(duration)
            {
                app.enter(&callback);
            }
        })
        .expect("failed to start Snow UI interval timer");
    Interval { _cancel: cancel }
}

#[cfg(target_arch = "wasm32")]
pub fn interval<F: Fn() + 'static>(duration: std::time::Duration, callback: F) -> Interval {
    // Keep the JS timer on the browser thread, leaving the widget handle Send + Sync.
    let app = crate::AppContext::current();
    let (cancel, receiver) = futures::channel::oneshot::channel();
    let timer = gloo_timers::callback::Interval::new(duration.as_millis() as u32, move || {
        app.enter(&callback)
    });
    run(async move {
        let _ = receiver.await;
        drop(timer);
    });
    Interval { _cancel: cancel }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    #[test]
    fn dropping_interval_releases_callback_without_waiting_for_next_tick() {
        use std::sync::mpsc;
        use std::time::Duration;
        let (tx, rx) = mpsc::channel();
        let timer = super::interval(Duration::from_secs(3600), move || {
            let _ = tx.send(());
        });
        drop(timer);
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod pressure_tests {
    use super::*;
    use futures::{FutureExt, channel::oneshot};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[test]
    fn worker_bounds_queued_and_active_jobs() {
        let (tx, rx) = mpsc::channel::<Job>(QUEUE_CAPACITY);
        let started = Arc::new(AtomicUsize::new(0));
        let mut releases = Vec::new();
        let mut worker = Box::pin(drive(rx));
        for round in 0..2 {
            let count = if round == 0 {
                QUEUE_CAPACITY
            } else {
                MAX_ACTIVE
            };
            for _ in 0..count {
                let started = started.clone();
                let (send, recv) = oneshot::channel::<()>();
                releases.push(send);
                assert!(
                    tx.try_send(Box::new(move || Box::pin(async move {
                        started.fetch_add(1, Ordering::Relaxed);
                        let _ = recv.await;
                    })))
                    .is_ok()
                );
            }
            assert_eq!(tx.capacity(), 0);
            assert!(worker.as_mut().now_or_never().is_none());
            assert_eq!(started.load(Ordering::Relaxed), MAX_ACTIVE);
        }
        drop(tx);
        drop(releases);
        futures::executor::block_on(worker);
        assert_eq!(started.load(Ordering::Relaxed), QUEUE_CAPACITY + MAX_ACTIVE);
    }

    #[test]
    fn abandoned_reservations_release_their_source_budget() {
        let app = crate::AppContext::new();
        app.set_callback_limit(std::num::NonZeroUsize::MIN);
        app.enter(|| {
            let source = Source::Form(crate::WidgetId::new());
            let pending = Callback::reserve(source).unwrap();
            assert!(Callback::reserve(source).is_none());
            assert!(Callback::reserve(Source::Button(crate::WidgetId::new())).is_some());
            drop(pending);
            assert!(Callback::reserve(source).is_some());
            assert_eq!(app.rejected_callbacks(), 1);
        });
    }
}
