//! Application-owned registries and scoped access for framework callbacks.
use std::{
    cell::RefCell,
    future::Future,
    sync::{Arc, Mutex, OnceLock},
};

#[derive(Default)]
pub(crate) struct Services {
    pub bus: crate::EventBus,
    pub budget: Mutex<crate::runtime::Budget>,
    pub clicks: Mutex<crate::ClickHandlerList>,
    #[cfg(not(target_arch = "wasm32"))]
    pub window: Mutex<Option<WindowTarget>>,
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct WindowTarget {
    pub proxy: masonry_winit::app::EventLoopProxy,
    pub id: masonry_winit::app::WindowId,
    pub pending: bool,
}

/// An isolated application. Clones share the same registrations and window.
#[derive(Clone, Default)]
pub struct AppContext(pub(crate) Arc<Services>);

thread_local! {
    static CURRENT: RefCell<Option<AppContext>> = const { RefCell::new(None) };
}

impl AppContext {
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the maximum outstanding callbacks per button, form or handler
    /// instance. Existing jobs finish normally. One skips repeats while busy.
    pub fn set_callback_limit(&self, limit: std::num::NonZeroUsize) {
        self.0.budget.lock().unwrap().limit = limit.get();
    }

    /// Total callbacks refused by per-source or shared queue limits.
    pub fn rejected_callbacks(&self) -> u64 {
        self.0.budget.lock().unwrap().rejected
    }

    /// Outside an explicit scope the convenience functions share a default application.
    pub fn current() -> Self {
        static DEFAULT: OnceLock<AppContext> = OnceLock::new();
        CURRENT
            .with_borrow(|slot| slot.clone())
            .unwrap_or_else(|| DEFAULT.get_or_init(Self::new).clone())
    }

    /// Run synchronous work in this application, restoring the previous scope on unwind.
    pub fn enter<T>(&self, work: impl FnOnce() -> T) -> T {
        struct Restore(Option<AppContext>);
        impl Drop for Restore {
            fn drop(&mut self) {
                drop(CURRENT.replace(self.0.take()));
            }
        }
        let _restore = Restore(CURRENT.replace(Some(self.clone())));
        work()
    }

    /// Bind each poll separately so suspended tasks never change another task's context.
    pub async fn scope<F: Future>(&self, future: F) -> F::Output {
        let mut future = std::pin::pin!(future);
        std::future::poll_fn(|cx| self.enter(|| future.as_mut().poll(cx))).await
    }

    pub fn launch(&self, builder: impl FnOnce() -> crate::World) {
        self.enter(|| crate::launch(builder))
    }

    pub fn event_bus(&self) -> crate::EventBusHandle {
        crate::EventBusHandle {
            app: Arc::downgrade(&self.0),
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::{sync::mpsc, time::Duration};

    #[test]
    fn nested_context_restores_outer_application_after_unwind() {
        let outer = AppContext::new();
        let inner = AppContext::new();
        outer.enter(|| {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                inner.enter(|| panic!("failed builder"))
            }));
            assert!(Arc::ptr_eq(&outer.0, &AppContext::current().0));
        });
    }

    #[test]
    fn callbacks_and_intervals_inherit_their_application() {
        let app = AppContext::new();
        let (tx, rx) = mpsc::channel();
        let (result, callback) = mpsc::channel();
        let timer = app.enter(|| {
            crate::runtime::Callback::reserve(crate::runtime::Source::Button(
                crate::WidgetId::new(),
            ))
            .unwrap()
            .spawn(move || async move {
                tokio::task::yield_now().await;
                result.send(AppContext::current()).unwrap();
            });
            crate::runtime::interval(Duration::from_millis(10), move || {
                let _ = tx.send(AppContext::current());
            })
        });
        for receiver in [callback, rx] {
            let owner = receiver.recv_timeout(Duration::from_secs(3)).unwrap();
            assert!(Arc::ptr_eq(&app.0, &owner.0));
        }
        drop(timer);
    }
}
