use crate::traits::{Message, MessageContext, MessageHandler};
use std::future::Future;
use std::pin::Pin;
#[cfg(not(target_arch = "wasm32"))]
use tokio::sync::mpsc;

type ErasedMessage = std::sync::Arc<dyn std::any::Any + Send + Sync>;
type HandlerFuture = Pin<Box<dyn Future<Output = ()> + 'static>>;
type ErasedHandlerList = Vec<std::sync::Arc<dyn ErasedHandler>>;
type HandlerRegistry = std::collections::HashMap<std::any::TypeId, ErasedHandlerList>;
type SharedHandlerRegistry = std::sync::Arc<std::sync::Mutex<HandlerRegistry>>;
type MessageSender = futures::channel::mpsc::UnboundedSender<()>;
type SubscriberRegistry = std::collections::HashMap<std::any::TypeId, Vec<MessageSender>>;

// The futures own their handlers. Never poll user code under the registry lock.
fn snapshot(handlers: &SharedHandlerRegistry, message: ErasedMessage) -> Vec<HandlerFuture> {
    let registry = handlers.lock().unwrap_or_else(|e| e.into_inner());
    registry
        .get(&message.as_ref().type_id())
        .into_iter()
        .flatten()
        .map(|handler| handler.handle_any(message.clone()))
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn run_event_worker(
    mut receiver: mpsc::UnboundedReceiver<ErasedMessage>,
    handlers: SharedHandlerRegistry,
) {
    std::thread::Builder::new()
        .name("snow-ui-event-worker".to_string())
        .spawn(move || {
            crate::runtime::run(async move {
                while let Some(message) = receiver.recv().await {
                    for future in snapshot(&handlers, message) {
                        future.await;
                    }
                    crate::request_render_refresh_for_active_window();
                }
            });
        })
        .expect("failed to start event bus worker");
}

/// An async-capable event bus used by examples to send and subscribe to typed messages.
/// This implementation is thread-safe using `Arc<Mutex>`.
pub struct EventBus {
    inner: std::sync::Arc<std::sync::Mutex<SubscriberRegistry>>,
    // Registered handlers keyed by message TypeId
    handlers: SharedHandlerRegistry,
    #[cfg(not(target_arch = "wasm32"))]
    queue: mpsc::UnboundedSender<ErasedMessage>,
    #[cfg(target_arch = "wasm32")]
    dispatch: std::sync::Arc<futures::lock::Mutex<()>>,
}

impl EventBus {
    pub fn new() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let (queue, receiver) = mpsc::unbounded_channel();
        let handlers = std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()));
        #[cfg(not(target_arch = "wasm32"))]
        run_event_worker(receiver, handlers.clone());
        Self {
            inner: Default::default(),
            #[cfg(target_arch = "wasm32")]
            dispatch: Default::default(),
            handlers,
            #[cfg(not(target_arch = "wasm32"))]
            queue,
        }
    }

    /// Send a typed message synchronously to subscribers and enqueue registered handlers.
    /// Handler futures are executed asynchronously by the event bus worker.
    pub fn send<T: Message + Send + Sync>(&self, msg: T) {
        let arc = std::sync::Arc::new(msg) as std::sync::Arc<dyn std::any::Any + Send + Sync>;
        let subscribers = self
            .inner
            .lock()
            .unwrap()
            .get(&std::any::TypeId::of::<T>())
            .cloned()
            .unwrap_or_default();
        tracing::trace!(
            message_type = std::any::type_name::<T>(),
            subscribers = subscribers.len(),
            "dispatching message"
        );
        for tx in subscribers {
            let _ = tx.unbounded_send(());
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.queue.send(arc).is_err() {
            tracing::error!(
                message_type = std::any::type_name::<T>(),
                "event worker disconnected"
            );
        }
        #[cfg(target_arch = "wasm32")]
        {
            let futures = snapshot(&self.handlers, arc);
            let dispatch = self.dispatch.clone();
            crate::runtime::run(async move {
                // Avoid synchronously re-locking a suspended handler on the JS thread.
                let _dispatch = dispatch.lock().await;
                for future in futures {
                    future.await;
                }
                crate::web::request_render_refresh();
            });
        }
    }

    /// Subscribe to messages of type `T`.
    /// Returns a receiver which yields notifications when messages of that type arrive.
    pub fn subscribe<T: Message + Send + Sync>(&self) -> EventBusReceiver<T> {
        let (tx, rx) = futures::channel::mpsc::unbounded();
        let mut guard = self.inner.lock().unwrap();
        guard
            .entry(std::any::TypeId::of::<T>())
            .or_default()
            .push(tx);
        EventBusReceiver {
            key: std::any::TypeId::of::<T>(),
            registry: std::sync::Arc::downgrade(&self.inner),
            rx,
            _marker: std::marker::PhantomData,
        }
    }

    /// Register a handler instance (wrapped in `Arc<Mutex<_>>`) that implements
    /// `MessageHandler<T>` so it will be invoked when messages of type `T` are sent.
    pub fn register_handler<H, T>(&self, handler: std::sync::Arc<std::sync::Mutex<H>>)
    where
        H: MessageHandler<T> + 'static + Send + Sync,
        T: Message + 'static + Send + Sync,
    {
        let key = std::any::TypeId::of::<T>();
        let entry: std::sync::Arc<dyn ErasedHandler> = std::sync::Arc::new(HandlerBox::<H, T> {
            h: handler,
            _marker: std::marker::PhantomData,
        });
        self.handlers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(key)
            .or_default()
            .push(entry.clone());
        let handlers = std::sync::Arc::downgrade(&self.handlers);
        let weak = std::sync::Arc::downgrade(&entry);
        crate::launch_scope::on_exit(move || {
            if let (Some(handlers), Some(entry)) = (handlers.upgrade(), weak.upgrade()) {
                let mut registry = handlers.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(list) = registry.get_mut(&key) {
                    list.retain(|other| !std::sync::Arc::ptr_eq(other, &entry));
                    if list.is_empty() {
                        registry.remove(&key);
                    }
                }
            }
        });
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

/// Receiver wrapper that yields a notification when a message of type `T` is received.
pub struct EventBusReceiver<T> {
    key: std::any::TypeId,
    registry: std::sync::Weak<std::sync::Mutex<SubscriberRegistry>>,
    rx: futures::channel::mpsc::UnboundedReceiver<()>,
    _marker: std::marker::PhantomData<T>,
}

impl<T> Drop for EventBusReceiver<T> {
    fn drop(&mut self) {
        if let Some(registry) = self.registry.upgrade() {
            let mut registry = registry.lock().unwrap_or_else(|e| e.into_inner());
            let key = self.key;
            if let Some(senders) = registry.get_mut(&key) {
                senders.retain(|tx| !tx.is_connected_to(&self.rx));
                if senders.is_empty() {
                    registry.remove(&key);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventBusRecvError;

impl<T: Message + Send + Sync> EventBusReceiver<T> {
    /// Wait for the next message of type `T`.
    /// Returns `Ok(())` when a message arrives, or `Err(EventBusRecvError)` if the sender closed.
    pub async fn recv(&mut self) -> Result<(), EventBusRecvError> {
        use futures::StreamExt;
        if self.rx.next().await.is_some() {
            Ok(())
        } else {
            Err(EventBusRecvError)
        }
    }
}

/// Trait used to type-erase message handlers so we can store them in a single map.
trait ErasedHandler: Send + Sync {
    fn handle_any(&self, msg: ErasedMessage) -> HandlerFuture;
}

/// A concrete wrapper that holds an `Arc<Mutex<H>>` where `H: MessageHandler<T>`.
struct HandlerBox<H, T>
where
    H: MessageHandler<T> + 'static + Send + Sync,
    T: Message + 'static + Send + Sync,
{
    h: std::sync::Arc<std::sync::Mutex<H>>,
    _marker: std::marker::PhantomData<T>,
}

impl<H, T> ErasedHandler for HandlerBox<H, T>
where
    H: MessageHandler<T> + 'static + Send + Sync,
    T: Message + 'static + Send + Sync,
{
    #[allow(clippy::await_holding_lock)]
    fn handle_any(&self, msg: ErasedMessage) -> HandlerFuture {
        let handler = self.h.clone();
        Box::pin(async move {
            if let Some(message) = msg.downcast_ref::<T>() {
                let mut context = MessageContext::default();
                // Handler state is mutable and must stay serialized while its async callback runs.
                let mut handler = handler
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                handler.handle(message, &mut context).await;
            }
        })
    }
}

static EVENT_BUS: std::sync::OnceLock<EventBus> = std::sync::OnceLock::new();

fn get_event_bus() -> &'static EventBus {
    EVENT_BUS.get_or_init(EventBus::new)
}

/// A small `EventBus` handle that proxies into a global `EventBus` instance.
#[derive(Clone, Copy)]
pub struct EventBusHandle;

impl EventBusHandle {
    pub fn send<T: Message + Send + Sync>(&self, msg: T) {
        get_event_bus().send(msg);
    }

    pub fn subscribe<T: Message + Send + Sync>(&self) -> EventBusReceiver<T> {
        get_event_bus().subscribe::<T>()
    }

    /// Register a handler instance for messages of type `T` with the global event bus.
    /// The handler should be wrapped in `Arc<Mutex<_>>` since the bus stores an `Arc`.
    pub fn register_handler<H, T>(&self, h: std::sync::Arc<std::sync::Mutex<H>>)
    where
        H: MessageHandler<T> + 'static + Send + Sync,
        T: Message + 'static + Send + Sync,
    {
        get_event_bus().register_handler::<H, T>(h)
    }
}

pub fn event_bus() -> EventBusHandle {
    EventBusHandle {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug)]
    struct PingMsg {}

    impl Message for PingMsg {}

    #[derive(Default)]
    struct PingHandler {
        count: usize,
    }

    impl MessageHandler<PingMsg> for PingHandler {
        async fn handle(&mut self, _: &PingMsg, _: &mut MessageContext) {
            self.count += 1;
        }
    }

    #[derive(Clone, Debug)]
    struct SlowPingMsg;

    impl Message for SlowPingMsg {}

    #[derive(Default)]
    struct SlowPingHandler {
        completed: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }

    impl MessageHandler<SlowPingMsg> for SlowPingHandler {
        async fn handle(&mut self, _: &SlowPingMsg, _: &mut MessageContext) {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            self.completed
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    #[test]
    fn event_bus_routes_generic_messages_to_registered_handlers() {
        let handler = std::sync::Arc::new(std::sync::Mutex::new(PingHandler::default()));
        let handler_for_bus = handler.clone();
        event_bus().register_handler::<PingHandler, PingMsg>(handler_for_bus);
        event_bus().send(PingMsg {});

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        while handler.lock().unwrap().count == 0 && std::time::Instant::now() < deadline {
            std::thread::yield_now();
        }

        assert_eq!(handler.lock().unwrap().count, 1);
    }

    #[test]
    fn send_returns_before_async_handler_completes() {
        let completed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let handler = std::sync::Arc::new(std::sync::Mutex::new(SlowPingHandler {
            completed: completed.clone(),
        }));
        event_bus().register_handler::<SlowPingHandler, SlowPingMsg>(handler);

        let started = std::time::Instant::now();
        event_bus().send(SlowPingMsg);
        assert!(started.elapsed() < std::time::Duration::from_millis(40));

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        while !completed.load(std::sync::atomic::Ordering::SeqCst)
            && std::time::Instant::now() < deadline
        {
            std::thread::yield_now();
        }
        assert!(completed.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[test]
    fn subscriptions_unregister_individually_and_do_not_keep_bus_alive() {
        let bus = EventBus::new();
        let first = bus.subscribe::<PingMsg>();
        let mut second = bus.subscribe::<PingMsg>();
        drop(first);
        assert_eq!(bus.inner.lock().unwrap().values().next().unwrap().len(), 1);
        bus.send(PingMsg {});
        assert_eq!(futures::executor::block_on(second.recv()), Ok(()));
        drop(second);
        assert!(bus.inner.lock().unwrap().is_empty());
        let mut last = bus.subscribe::<PingMsg>();
        drop(bus);
        assert_eq!(
            futures::executor::block_on(last.recv()),
            Err(EventBusRecvError)
        );
    }

    #[test]
    fn launch_releases_only_its_own_handlers() {
        use std::sync::{Arc, Mutex};
        let bus = EventBus::new();
        let global = Arc::new(Mutex::new(PingHandler::default()));
        bus.register_handler(global.clone());
        let (weak, scope) = crate::launch_scope::LaunchScope::build(|| {
            let local = Arc::new(Mutex::new(PingHandler::default()));
            bus.register_handler(local.clone());
            Arc::downgrade(&local)
        });
        assert!(weak.upgrade().is_some());
        drop(scope);
        assert!(weak.upgrade().is_none());
        assert_eq!(Arc::strong_count(&global), 2);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn worker_supports_reentrant_registration_and_reuses_runtime() {
        use std::sync::{Arc, Mutex, Weak, mpsc};
        use std::time::Duration;
        struct Register {
            bus: Weak<EventBus>,
            done: mpsc::Sender<tokio::runtime::Id>,
        }
        impl MessageHandler<PingMsg> for Register {
            async fn handle(&mut self, _: &PingMsg, _: &mut MessageContext) {
                tokio::task::yield_now().await;
                self.bus
                    .upgrade()
                    .unwrap()
                    .register_handler(Arc::new(Mutex::new(PingHandler::default())));
                self.done
                    .send(tokio::runtime::Handle::current().id())
                    .unwrap();
            }
        }
        let bus = Arc::new(EventBus::new());
        let (done, rx) = mpsc::channel();
        bus.register_handler(Arc::new(Mutex::new(Register {
            bus: Arc::downgrade(&bus),
            done,
        })));
        bus.send(PingMsg {});
        bus.send(PingMsg {});
        let first = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(first, rx.recv_timeout(Duration::from_secs(2)).unwrap());
    }
}
