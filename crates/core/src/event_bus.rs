use crate::traits::{Message, MessageContext, MessageHandler};
/// FIFO async lock shared by every registration of a handler instance.
pub use tokio::sync::Mutex as HandlerMutex;

type ErasedMessage = std::sync::Arc<dyn std::any::Any + Send + Sync>;
type ErasedHandlerList = Vec<std::sync::Arc<dyn ErasedHandler>>;
type HandlerRegistry = std::collections::HashMap<std::any::TypeId, ErasedHandlerList>;
type SharedHandlerRegistry = std::sync::Arc<std::sync::Mutex<HandlerRegistry>>;
const SUBSCRIBER_CAPACITY: usize = 256;

#[derive(Clone)]
struct MessageSender {
    tx: tokio::sync::mpsc::Sender<()>,
    missed: std::sync::Arc<std::sync::atomic::AtomicU64>,
}
type SubscriberRegistry = std::collections::HashMap<std::any::TypeId, Vec<MessageSender>>;

/// An async-capable event bus used by examples to send and subscribe to typed messages.
/// This implementation is thread-safe using `Arc<Mutex>`.
pub struct EventBus {
    inner: std::sync::Arc<std::sync::Mutex<SubscriberRegistry>>,
    // Registered handlers keyed by message TypeId
    handlers: SharedHandlerRegistry,
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            inner: Default::default(),
            handlers: Default::default(),
        }
    }

    /// Send a typed message synchronously to subscribers and enqueue registered handlers.
    /// Handler futures are executed asynchronously on the shared callback runtime.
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
            if let Err(tokio::sync::mpsc::error::TrySendError::Full(_)) = tx.tx.try_send(()) {
                tx.missed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
        }
        // Snapshot registrations at send time. User code runs outside both registries.
        let handlers = self
            .handlers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&std::any::TypeId::of::<T>())
            .cloned()
            .unwrap_or_default();
        for handler in handlers {
            handler.enqueue(arc.clone());
        }
    }

    /// Subscribe to messages of type `T`.
    /// Returns a receiver which yields notifications when messages of that type arrive.
    pub fn subscribe<T: Message + Send + Sync>(&self) -> EventBusReceiver<T> {
        let (tx, rx) = tokio::sync::mpsc::channel(SUBSCRIBER_CAPACITY);
        let subscriber = MessageSender {
            tx,
            missed: Default::default(),
        };
        let missed = subscriber.missed.clone();
        let mut guard = self.inner.lock().unwrap();
        guard
            .entry(std::any::TypeId::of::<T>())
            .or_default()
            .push(subscriber);
        EventBusReceiver {
            missed,
            key: std::any::TypeId::of::<T>(),
            registry: std::sync::Arc::downgrade(&self.inner),
            rx,
            _marker: std::marker::PhantomData,
        }
    }

    /// Register a handler instance (wrapped in `Arc<HandlerMutex<_>>`) that implements
    /// `MessageHandler<T>` so it will be invoked when messages of type `T` are sent.
    pub fn register_handler<H, T>(&self, handler: std::sync::Arc<HandlerMutex<H>>)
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
    rx: tokio::sync::mpsc::Receiver<()>,
    missed: std::sync::Arc<std::sync::atomic::AtomicU64>,
    _marker: std::marker::PhantomData<T>,
}

impl<T> Drop for EventBusReceiver<T> {
    fn drop(&mut self) {
        if let Some(registry) = self.registry.upgrade() {
            let mut registry = registry.lock().unwrap_or_else(|e| e.into_inner());
            let key = self.key;
            if let Some(senders) = registry.get_mut(&key) {
                senders.retain(|sender| !std::sync::Arc::ptr_eq(&sender.missed, &self.missed));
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
    fn closed() -> Self {
        let (_, rx) = tokio::sync::mpsc::channel(1);
        Self {
            missed: Default::default(),
            key: std::any::TypeId::of::<T>(),
            registry: std::sync::Weak::new(),
            rx,
            _marker: std::marker::PhantomData,
        }
    }

    /// Total notifications discarded because this receiver was full.
    pub fn missed(&self) -> u64 {
        self.missed.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Wait for the next message of type `T`.
    /// Returns `Ok(())` when a message arrives, or `Err(EventBusRecvError)` if the sender closed.
    pub async fn recv(&mut self) -> Result<(), EventBusRecvError> {
        if self.rx.recv().await.is_some() {
            Ok(())
        } else {
            Err(EventBusRecvError)
        }
    }
}

/// Trait used to type-erase message handlers so we can store them in a single map.
trait ErasedHandler: Send + Sync {
    fn enqueue(&self, msg: ErasedMessage);
}

/// A concrete wrapper that holds an `Arc<HandlerMutex<H>>` where `H: MessageHandler<T>`.
struct HandlerBox<H, T>
where
    H: MessageHandler<T> + 'static + Send + Sync,
    T: Message + 'static + Send + Sync,
{
    h: std::sync::Arc<HandlerMutex<H>>,
    _marker: std::marker::PhantomData<T>,
}

impl<H, T> ErasedHandler for HandlerBox<H, T>
where
    H: MessageHandler<T> + 'static + Send + Sync,
    T: Message + 'static + Send + Sync,
{
    fn enqueue(&self, msg: ErasedMessage) {
        // The job owns a strong reference, so this address stays unique until completion.
        let source = crate::runtime::Source::Handler(std::sync::Arc::as_ptr(&self.h) as usize);
        let Some(job) = crate::runtime::Callback::reserve(source) else {
            return;
        };
        let handler = self.h.clone();
        job.spawn(move || async move {
            if let Some(message) = msg.downcast_ref::<T>() {
                let mut context = MessageContext::default();
                handler.lock().await.handle(message, &mut context).await;
            }
        });
    }
}

/// A non-owning handle to the original application. Once it exits, sends and
/// registrations are ignored and subscriptions yield a closed receiver.
#[derive(Clone)]
pub struct EventBusHandle {
    pub(crate) app: std::sync::Weak<crate::context::Services>,
}

impl EventBusHandle {
    pub fn send<T: Message + Send + Sync>(&self, msg: T) {
        if let Some(owner) = self.app.upgrade() {
            let app = crate::AppContext(owner);
            app.enter(|| app.0.bus.send(msg));
        }
    }

    pub fn subscribe<T: Message + Send + Sync>(&self) -> EventBusReceiver<T> {
        match self.app.upgrade() {
            Some(app) => app.bus.subscribe::<T>(),
            None => EventBusReceiver::closed(),
        }
    }

    /// Register a handler instance for messages of type `T` with the application event bus.
    /// The handler should be wrapped in `Arc<HandlerMutex<_>>` since the bus stores an `Arc`.
    pub fn register_handler<H, T>(&self, h: std::sync::Arc<HandlerMutex<H>>)
    where
        H: MessageHandler<T> + 'static + Send + Sync,
        T: Message + 'static + Send + Sync,
    {
        if let Some(app) = self.app.upgrade() {
            app.bus.register_handler::<H, T>(h);
        }
    }
}

pub fn event_bus() -> EventBusHandle {
    crate::AppContext::current().event_bus()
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
        let handler = std::sync::Arc::new(HandlerMutex::new(PingHandler::default()));
        let handler_for_bus = handler.clone();
        event_bus().register_handler::<PingHandler, PingMsg>(handler_for_bus);
        event_bus().send(PingMsg {});

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        while handler.blocking_lock().count == 0 && std::time::Instant::now() < deadline {
            std::thread::yield_now();
        }

        assert_eq!(handler.blocking_lock().count, 1);
    }

    #[test]
    fn send_returns_before_async_handler_completes() {
        let completed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let handler = std::sync::Arc::new(HandlerMutex::new(SlowPingHandler {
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
        use std::sync::Arc;
        let bus = EventBus::new();
        let global = Arc::new(HandlerMutex::new(PingHandler::default()));
        bus.register_handler(global.clone());
        let (weak, scope) = crate::launch_scope::LaunchScope::build(|| {
            let local = Arc::new(HandlerMutex::new(PingHandler::default()));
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
        use std::sync::{Arc, Weak, mpsc};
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
                    .register_handler(Arc::new(HandlerMutex::new(PingHandler::default())));
                self.done
                    .send(tokio::runtime::Handle::current().id())
                    .unwrap();
            }
        }
        let bus = Arc::new(EventBus::new());
        let (done, rx) = mpsc::channel();
        bus.register_handler(Arc::new(HandlerMutex::new(Register {
            bus: Arc::downgrade(&bus),
            done,
        })));
        bus.send(PingMsg {});
        bus.send(PingMsg {});
        let first = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(first, rx.recv_timeout(Duration::from_secs(2)).unwrap());
    }
}
