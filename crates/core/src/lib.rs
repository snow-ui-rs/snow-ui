// Central facade for the `snow-ui` core crate.
//
// All implementation details are now split into separate modules for maintainability.

pub mod backend;
pub mod data;
pub mod elements;
pub mod event_bus;
pub mod handler;
mod launch_scope;
pub mod layout;
mod mount;
pub mod object;
pub mod runtime;
pub mod server_api;
pub mod state;
pub mod traits;
pub mod types;
#[cfg(target_arch = "wasm32")]
mod web;
pub mod widgets;

/// Platform-facing time types. The implementation can be replaced for WASM
/// without exposing the async runtime used by the core crate.
pub mod time {
    pub use std::time::Duration;
}

// Re-export the public API for ergonomic `snow_ui::...` usage.
#[cfg(not(target_arch = "wasm32"))]
pub use crate::backend::masonry_backend;
pub use crate::backend::{
    SnowAction, SnowApp, SnowComponent, SnowComponentInstance, SnowMessage, SnowNode, SnowRuntime,
    SnowState, SnowUpdate, SnowView, SnowWorld,
};
pub use crate::data::{Data, DataTypeMismatch};
pub use crate::elements::{
    Appearance, BodyType, Button, Element, Form, Girl, GirlActions, HairColor, IntervalTimer,
    SkinColor, SubmitHandler, Switch, Text, TextClock, TextInput,
};
pub use crate::event_bus::{EventBus, EventBusHandle, EventBusReceiver, event_bus};
pub use crate::handler::{
    HandlerRegistryEntry, has_registered_handlers, register_handlers_for_instance,
};
pub use crate::layout::{Board, Card, Row};
pub use crate::object::{Object, World};
pub use crate::server_api::ServerApi;
pub use crate::state::State;
pub use crate::traits::{
    ClickHandler, InnerMovement, InnerTicker, IntoObject, Message, MessageContext, MessageHandler,
    MessageReceiver, UpdateContext,
};
pub use crate::types::{HAlign, Size, VAlign, VIEWPORT_HEIGHT, VIEWPORT_WIDTH, WidgetId};

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
struct RenderRefresh;

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
struct ClockRefresh;

#[cfg(not(target_arch = "wasm32"))]
static EVENT_LOOP_PROXY: std::sync::OnceLock<masonry_winit::app::EventLoopProxy> =
    std::sync::OnceLock::new();
#[cfg(not(target_arch = "wasm32"))]
static ACTIVE_WINDOW_ID: std::sync::OnceLock<masonry_winit::app::WindowId> =
    std::sync::OnceLock::new();

#[cfg(not(target_arch = "wasm32"))]
static REFRESH_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn request_render_refresh_for_active_window() {
    #[cfg(target_arch = "wasm32")]
    crate::web::request_render_refresh();
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::atomic::Ordering;
        let (Some(proxy), Some(window_id)) = (EVENT_LOOP_PROXY.get(), ACTIVE_WINDOW_ID.get())
        else {
            return;
        };
        if REFRESH_PENDING.swap(true, Ordering::AcqRel) {
            return;
        }
        if proxy
            .send_event(masonry_winit::app::MasonryUserEvent::AsyncAction(
                *window_id,
                Box::new(RenderRefresh),
            ))
            .is_err()
        {
            REFRESH_PENDING.store(false, Ordering::Release);
            tracing::debug!("render refresh skipped after event loop closed");
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn request_clock_refresh_for_active_window() {
    let (Some(proxy), Some(window_id)) = (EVENT_LOOP_PROXY.get(), ACTIVE_WINDOW_ID.get()) else {
        return;
    };
    if proxy
        .send_event(masonry_winit::app::MasonryUserEvent::AsyncAction(
            *window_id,
            Box::new(ClockRefresh),
        ))
        .is_err()
    {
        tracing::debug!("clock refresh skipped after event loop closed");
    }
}

/// Run an async operation through Snow UI's runtime abstraction.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_async<F>(future: F)
where
    F: std::future::Future<Output = ()>,
{
    crate::runtime::run(future);
}

#[cfg(target_arch = "wasm32")]
pub fn run_async<F>(future: F)
where
    F: std::future::Future<Output = ()> + 'static,
{
    crate::runtime::run(async move {
        future.await;
        crate::web::request_render_refresh();
    });
}

// Pulled in by the old-day convenient prelude and `register_handler!` macro flow.
pub use inventory;

type ClickHandlerList =
    std::collections::HashMap<WidgetId, std::sync::Arc<dyn Fn() + Send + Sync + 'static>>;

static CLICK_HANDLERS: std::sync::OnceLock<std::sync::Mutex<ClickHandlerList>> =
    std::sync::OnceLock::new();

fn get_click_handlers() -> &'static std::sync::Mutex<ClickHandlerList> {
    CLICK_HANDLERS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

pub fn register_click_handler<F>(id: WidgetId, handler: F)
where
    F: Fn() + Send + Sync + 'static,
{
    let callback: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::new(handler);
    let weak = std::sync::Arc::downgrade(&callback);
    let previous = get_click_handlers()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(id, callback);
    drop(previous);
    launch_scope::on_exit(move || {
        if let Some(callback) = weak.upgrade() {
            let mut handlers = get_click_handlers()
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if handlers
                .get(&id)
                .is_some_and(|current| std::sync::Arc::ptr_eq(current, &callback))
            {
                handlers.remove(&id);
            }
        }
    });
}

/// Register a generated button without requiring its future to be Send.
#[doc(hidden)]
pub fn register_button_handler<T: ClickHandler + Send + 'static>(id: WidgetId, handler: T) {
    // Only callbacks for this button share the lock. Other controls can
    // continue to run while this handler is waiting for an async operation.
    let handler = std::sync::Arc::new(tokio::sync::Mutex::new(handler));
    register_click_handler(id, move || {
        let handler = handler.clone();
        runtime::spawn_callback(move || async move {
            handler.lock().await.on_click().await;
        });
    });
}

/// Dispatch the click callback associated with exactly one control identity.
pub fn trigger_click_handler(id: WidgetId) {
    let handler = get_click_handlers()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(&id)
        .cloned();
    if let Some(handler) = handler {
        handler();
    }
}

#[deprecated(note = "use trigger_click_handler with the clicked control's WidgetId")]
pub fn trigger_clicks() {
    // Deliberately no-op: there is no safe target to dispatch without an ID.
}

/// Macro to register a `MessageHandler` implementation and automatically submit it to inventory.
///
/// Actual implementation is the same behavior that existed in the legacy monolithic `lib.rs`.
#[macro_export]
macro_rules! register_handler {
    (
        impl MessageHandler<$msg_ty:ty> for $elem_ty:ty {
            $($impl_body:tt)*
        }
    ) => {
        impl $crate::MessageHandler<$msg_ty> for $elem_ty {
            $($impl_body)*
        }

        $crate::inventory::submit! {
            $crate::HandlerRegistryEntry {
                element_type_id: || ::std::any::TypeId::of::<$elem_ty>(),
                register_fn: |any_arc: &::std::sync::Arc<::std::sync::Mutex<dyn ::std::any::Any + Send + Sync>>| {
                    let borrowed = any_arc.lock().unwrap();
                    if borrowed.is::<$elem_ty>() {
                        drop(borrowed);
                        let ptr = ::std::sync::Arc::as_ptr(any_arc) as *const ::std::sync::Mutex<$elem_ty>;
                        ::std::mem::forget(any_arc.clone());
                        let concrete_arc = unsafe { ::std::sync::Arc::from_raw(ptr) };
                        $crate::event_bus().register_handler::<$elem_ty, $msg_ty>(concrete_arc);
                    }
                },
            }
        }
    };
}

/// Forwarding `obj!` macro to the `snow_ui_macros` procedural macro implementation.
#[macro_export]
macro_rules! obj {
    ($($t:tt)*) => {
        ::snow_ui_macros::obj!($($t)*)
    };
}

/// Helper macro used by examples (`lovely_girl`) to build action vectors.
#[macro_export]
macro_rules! actions {
    ($($action:expr),* $(,)?) => {
        vec![$($action),*]
    };
}

pub mod prelude {
    pub use super::{
        Appearance, Board, BodyType, Button, Card, ClickHandler, Data, DataTypeMismatch, Form,
        Girl, GirlActions, HAlign, HairColor, HandlerRegistryEntry, InnerMovement, InnerTicker,
        IntervalTimer, IntoObject, Message, MessageContext, MessageHandler, MessageReceiver,
        Object, Row, ServerApi, SkinColor, State, Switch, Text, TextClock, TextInput,
        UpdateContext, VAlign, VIEWPORT_HEIGHT, VIEWPORT_WIDTH, WidgetId, World, event_bus,
        has_registered_handlers, register_click_handler, register_handlers_for_instance, run_async,
        trigger_click_handler,
    };

    pub use crate::time::Duration;

    pub use super::inventory;
    pub use crate::actions;
    pub use crate::register_handler;
    pub use snow_ui_macros::{IntoObject, Message, element, message};
    pub use snow_ui_macros::{list, obj};

    pub fn default<T: Default>() -> T {
        T::default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run_masonry_window(world: World) {
    use masonry::core::{ErasedAction, WidgetId};
    use masonry::dpi::LogicalSize;
    use masonry::widgets::{ButtonPress, TextAction};
    use masonry_winit::app::{AppDriver, DriverCtx, EventLoop, NewWindow, WindowId};
    use masonry_winit::winit::window::Window;

    use crate::mount::Region;
    use crate::object::Native;

    struct LaunchDriver {
        window_id: WindowId,
        region: Region<Native>,
        clock: Option<runtime::Interval>,
    }

    impl LaunchDriver {
        fn sync_clock(&mut self) {
            if self.region.has_clocks() {
                self.clock.get_or_insert_with(|| {
                    runtime::interval(
                        std::time::Duration::from_secs(1),
                        request_clock_refresh_for_active_window,
                    )
                });
            } else {
                self.clock = None;
            }
        }
    }

    impl AppDriver for LaunchDriver {
        fn on_action(
            &mut self,
            window_id: WindowId,
            ctx: &mut DriverCtx<'_>,
            widget_id: WidgetId,
            action: ErasedAction,
        ) {
            debug_assert_eq!(window_id, self.window_id);
            if let Some(TextAction::Changed(value) | TextAction::Entered(value)) =
                action.downcast_ref::<TextAction>()
            {
                self.region.find(&mut |region| {
                    let input = region.inputs.iter_mut().find(|input| {
                        ctx.render_root(window_id)
                            .get_widget_with_tag(input.handle)
                            .is_some_and(|widget| widget.id() == widget_id)
                    })?;
                    input.edit(value.clone());
                    Some(())
                });
            } else if action.is::<ButtonPress>() {
                let id = self.region.find(&mut |region| {
                    region.platform.clicks.iter().find_map(|(tag, id)| {
                        ctx.render_root(window_id)
                            .get_widget_with_tag(*tag)
                            .is_some_and(|widget| widget.id() == widget_id)
                            .then_some(*id)
                    })
                });
                if let Some(id) = id {
                    crate::trigger_click_handler(id);
                    request_render_refresh_for_active_window();
                }
            }
        }

        fn on_async_action(
            &mut self,
            window_id: WindowId,
            ctx: &mut DriverCtx<'_>,
            action: ErasedAction,
        ) {
            let renderer = ctx.render_root(window_id);
            if action.is::<RenderRefresh>() {
                REFRESH_PENDING.store(false, std::sync::atomic::Ordering::Release);
                self.region.refresh(renderer);
                self.sync_clock();
            } else if action.is::<ClockRefresh>() {
                self.region.tick(renderer);
            }
        }
    }

    let mut region = Region::default();
    let main_widget = world.root.mount_native(&mut region).erased();
    let event_loop = EventLoop::with_user_event().build().unwrap();
    let _ = EVENT_LOOP_PROXY.set(event_loop.create_proxy());
    let _ = ACTIVE_WINDOW_ID.set(WindowId::next());
    let window_size = LogicalSize::new(500.0, 300.0);
    let window_attributes = Window::default_attributes()
        .with_title("Snow UI")
        .with_resizable(true)
        .with_min_inner_size(window_size);

    let mut driver = LaunchDriver {
        window_id: *ACTIVE_WINDOW_ID.get().unwrap(),
        region,
        clock: None,
    };
    driver.sync_clock();

    masonry_winit::app::run_with(
        event_loop,
        vec![NewWindow::new_with_id(
            driver.window_id,
            window_attributes,
            main_widget,
        )],
        driver,
        masonry::theme::default_property_set(),
    )
    .unwrap();
}

/// Launch the UI using a builder function that returns a `World`.
///
/// Registrations and timers created synchronously in the builder are released
/// on window exit or when the next Web launch replaces this one. Registrations
/// made outside the builder remain independent of the launch.
///
/// Example: `snow_ui::launch(world);` where `fn world() -> World { ... }`.
pub fn launch<F: FnOnce() -> World>(builder: F) {
    tracing::debug!(platform = std::env::consts::ARCH, "launching world");
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (world, _scope) = launch_scope::LaunchScope::build(builder);
        run_masonry_window(world);
    }
    #[cfg(target_arch = "wasm32")]
    {
        let (world, scope) = launch_scope::LaunchScope::build(builder);
        scope.activate();
        crate::web::launch_world(world);
    }
}

/// Launch a concrete library `World` immediately.
pub fn launch_world(world: World) {
    launch(|| world);
}

/// Launch a concrete `Object` as the app root.
pub fn launch_object(object: Object) {
    launch_world(World {
        root: object,
        data: Data::default(),
    });
}

/// Launch a Snow component tree as the app root.
pub fn launch_component(component: SnowComponent) {
    launch_world(component.into_world());
}

/// Launch a Snow node tree as the app root.
pub fn launch_root(root: SnowNode) {
    launch_world(World {
        root: root.into(),
        data: Data::default(),
    });
}
