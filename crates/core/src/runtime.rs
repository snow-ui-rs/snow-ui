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
    wasm_bindgen_futures::spawn_local(future);
}

/// Move the factory to a shared worker before constructing the future.
/// ClickHandler futures may contain thread-local, non-Send state.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn spawn_callback<F, Fut>(start: F)
where
    F: FnOnce() -> Fut + Send + 'static,
    Fut: std::future::Future<Output = ()> + 'static,
{
    use futures::{FutureExt, StreamExt, channel::mpsc, future::LocalBoxFuture};
    type Job = Box<dyn FnOnce() -> LocalBoxFuture<'static, ()> + Send>;
    static WORKER: std::sync::OnceLock<mpsc::UnboundedSender<Job>> = std::sync::OnceLock::new();

    let sender = WORKER.get_or_init(|| {
        let (sender, jobs) = mpsc::unbounded::<Job>();
        std::thread::Builder::new()
            .name("snow-ui-callbacks".into())
            .spawn(move || {
                run(jobs.for_each_concurrent(None, |job| async move {
                    let task = std::panic::AssertUnwindSafe(async move { job().await });
                    if task.catch_unwind().await.is_err() {
                        tracing::error!("UI callback panicked");
                    }
                    crate::request_render_refresh_for_active_window();
                }));
            })
            .expect("failed to start callback worker");
        sender
    });
    if sender
        .unbounded_send(Box::new(move || Box::pin(start())))
        .is_err()
    {
        tracing::error!("callback worker disconnected");
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn spawn_callback<F, Fut>(start: F)
where
    F: FnOnce() -> Fut + 'static,
    Fut: std::future::Future<Output = ()> + 'static,
{
    crate::run_async(async move { start().await });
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
    let (cancel, receiver) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("snow-ui-interval-timer".to_string())
        .spawn(move || {
            while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
                receiver.recv_timeout(duration)
            {
                callback();
            }
        })
        .expect("failed to start Snow UI interval timer");
    Interval { _cancel: cancel }
}

#[cfg(target_arch = "wasm32")]
pub fn interval<F: Fn() + 'static>(duration: std::time::Duration, callback: F) -> Interval {
    // Keep the JS timer on the browser thread, leaving the widget handle Send + Sync.
    let (cancel, receiver) = futures::channel::oneshot::channel();
    let timer = gloo_timers::callback::Interval::new(duration.as_millis() as u32, callback);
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
