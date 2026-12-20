//! Resources created synchronously by the world builder belong to this launch.
use std::cell::RefCell;

#[derive(Default)]
pub(crate) struct LaunchScope(Vec<Box<dyn FnOnce()>>);

thread_local! {
    static BUILDING: RefCell<Option<LaunchScope>> = const { RefCell::new(None) };
    #[cfg(target_arch = "wasm32")]
    static ACTIVE: RefCell<Option<LaunchScope>> = const { RefCell::new(None) };
}

pub(crate) fn on_exit(cleanup: impl FnOnce() + 'static) {
    BUILDING.with(|slot| {
        if let Some(scope) = slot.borrow_mut().as_mut() {
            scope.0.push(Box::new(cleanup));
        }
    });
}

impl LaunchScope {
    pub(crate) fn build<T>(builder: impl FnOnce() -> T) -> (T, Self) {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                drop(BUILDING.take());
            }
        }
        #[cfg(target_arch = "wasm32")]
        drop(ACTIVE.take());
        BUILDING.with(|slot| {
            assert!(slot.borrow().is_none(), "nested Snow UI launch");
            slot.replace(Some(Self::default()));
        });
        let _reset = Reset;
        let result = builder();
        (result, BUILDING.take().unwrap())
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn activate(self) {
        ACTIVE.set(Some(self));
    }
}

impl Drop for LaunchScope {
    fn drop(&mut self) {
        tracing::debug!(resources = self.0.len(), "releasing launch resources");
        for cleanup in self.0.drain(..).rev() {
            cleanup();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn click_callbacks_are_released_even_if_build_panics() {
        let value = Arc::new(());
        let weak = Arc::downgrade(&value);
        let result = std::panic::catch_unwind(|| {
            LaunchScope::build(|| {
                crate::register_click_handler(crate::WidgetId::new(), move || {
                    let _ = &value;
                });
                panic!("builder failed");
            });
        });
        assert!(result.is_err());
        assert!(weak.upgrade().is_none());
        let _ = LaunchScope::build(|| ());
    }
}
