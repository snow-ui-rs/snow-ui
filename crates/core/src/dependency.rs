//! State reads subscribe the currently evaluated binding, including conditional reads.
//! Only indices cross threads. Platform handles stay on the UI thread.
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::{
    Arc, Mutex, Weak,
    atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Target {
    Label(usize),
    Input(usize),
}

pub(crate) type Dirty = Arc<Mutex<BTreeSet<Target>>>;
#[derive(Debug)]
struct Reader {
    queue: Weak<Mutex<BTreeSet<Target>>>,
    target: Target,
    app: Weak<crate::context::Services>,
}
type Readers = Mutex<HashMap<u64, Reader>>;

#[derive(Clone, Debug, Default)]
pub(crate) struct Signal(Arc<Readers>);

pub(crate) struct Subscription {
    id: u64,
    dirty: Dirty,
    target: Target,
    sources: Vec<Weak<Readers>>,
}

thread_local! {
    static CURRENT: RefCell<Option<Subscription>> = const { RefCell::new(None) };
}

impl Signal {
    pub fn read(&self) {
        CURRENT.with_borrow_mut(|current| {
            if let Some(sub) = current {
                let mut readers = self.0.lock().unwrap();
                if readers
                    .insert(
                        sub.id,
                        Reader {
                            queue: Arc::downgrade(&sub.dirty),
                            target: sub.target,
                            app: Arc::downgrade(&crate::AppContext::current().0),
                        },
                    )
                    .is_none()
                {
                    sub.sources.push(Arc::downgrade(&self.0));
                }
            }
        });
    }

    pub fn notify(&self) {
        // A state may be written by a thread outside the mounting application.
        let current = crate::AppContext::current();
        let mut apps: Vec<crate::AppContext> = Vec::new();
        for reader in self.0.lock().unwrap().values() {
            if let Some(queue) = reader.queue.upgrade() {
                queue.lock().unwrap().insert(reader.target);
                if let Some(app) = reader.app.upgrade() {
                    if !Arc::ptr_eq(&current.0, &app)
                        && !apps.iter().any(|other| Arc::ptr_eq(&other.0, &app))
                    {
                        apps.push(crate::AppContext(app));
                    }
                }
            }
        }
        crate::request_render_refresh_for_active_window();
        for app in apps {
            app.enter(crate::request_render_refresh_for_active_window);
        }
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        for source in &self.sources {
            if let Some(readers) = source.upgrade() {
                readers.lock().unwrap().remove(&self.id);
            }
        }
    }
}

impl Subscription {
    pub fn is_empty(&self) -> bool {
        self.sources.is_empty()
    }

    pub fn track<T>(dirty: &Dirty, target: Target, read: impl FnOnce() -> T) -> (T, Self) {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        struct Restore(Option<Subscription>);
        impl Drop for Restore {
            fn drop(&mut self) {
                CURRENT.set(self.0.take());
            }
        }
        let _restore = Restore(CURRENT.replace(Some(Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            dirty: dirty.clone(),
            target,
            sources: Vec::new(),
        })));
        (read(), CURRENT.take().unwrap())
    }
}
