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
    seen: usize,
}

thread_local! {
    static CURRENT: RefCell<Option<Subscription>> = const { RefCell::new(None) };
}

impl Signal {
    pub fn read(&self) {
        CURRENT.with_borrow_mut(|current| {
            if let Some(sub) = current {
                // Reuse the stable prefix of a binding's read sequence. On a
                // branch change, retire only the suffix and track the new reads.
                if let Some(source) = sub.sources.get(sub.seen) {
                    if source.as_ptr() == Arc::as_ptr(&self.0) {
                        sub.seen += 1;
                        return;
                    }
                    sub.detach_from(sub.seen);
                }
                let mut readers = self.0.lock().unwrap();
                if let std::collections::hash_map::Entry::Vacant(entry) = readers.entry(sub.id) {
                    entry.insert(Reader {
                        queue: Arc::downgrade(&sub.dirty),
                        target: sub.target,
                        app: Arc::downgrade(&crate::AppContext::current().0),
                    });
                    sub.sources.push(Arc::downgrade(&self.0));
                    sub.seen += 1;
                }
            }
        });
    }

    fn enqueue(&self) -> Vec<crate::AppContext> {
        // Only wake owners with newly queued work. A writer can be outside
        // every observing application. Release registry locks before dispatch.
        let mut apps: Vec<crate::AppContext> = Vec::new();
        for reader in self.0.lock().unwrap().values() {
            let Some(queue) = reader.queue.upgrade() else {
                continue;
            };
            if queue.lock().unwrap().insert(reader.target)
                && !apps
                    .iter()
                    .any(|app| Arc::as_ptr(&app.0) == reader.app.as_ptr())
                && let Some(owner) = reader.app.upgrade()
            {
                apps.push(crate::AppContext(owner));
            }
        }
        apps
    }

    pub fn notify(&self) {
        for app in self.enqueue() {
            app.enter(crate::request_render_refresh_for_active_window);
        }
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.detach_from(0);
    }
}

impl Subscription {
    fn detach_from(&mut self, index: usize) {
        for source in self.sources.drain(index..) {
            if let Some(readers) = source.upgrade() {
                readers.lock().unwrap().remove(&self.id);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.sources.is_empty()
    }

    pub fn track<T>(dirty: &Dirty, target: Target, read: impl FnOnce() -> T) -> (T, Self) {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            dirty: dirty.clone(),
            target,
            sources: Vec::new(),
            seen: 0,
        }
        .evaluate(read)
    }

    pub fn evaluate<T>(mut self, read: impl FnOnce() -> T) -> (T, Self) {
        self.seen = 0;
        struct Restore(Option<Subscription>);
        impl Drop for Restore {
            fn drop(&mut self) {
                CURRENT.set(self.0.take());
            }
        }
        let _restore = Restore(CURRENT.replace(Some(self)));
        let result = read();
        let mut sub = CURRENT.take().unwrap();
        sub.detach_from(sub.seen);
        (result, sub)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AppContext;

    #[test]
    fn only_newly_dirty_owners_are_scheduled() {
        let signal = Signal::default();
        assert!(signal.enqueue().is_empty());
        let a = AppContext::new();
        let b = AppContext::new();
        let first = Dirty::default();
        let second = Dirty::default();
        let observe = |app: &AppContext, dirty: &Dirty, index| {
            app.enter(|| Subscription::track(dirty, Target::Label(index), || signal.read()).1)
        };
        let _a1 = observe(&a, &first, 1);
        let _a2 = observe(&a, &first, 2);
        let _b = observe(&b, &second, 1);
        assert_eq!(signal.enqueue().len(), 2);
        assert!(signal.enqueue().is_empty());
        assert_eq!(first.lock().unwrap().len(), 2);
        second.lock().unwrap().clear();
        let owners = signal.enqueue();
        assert_eq!(owners.len(), 1);
        assert!(Arc::ptr_eq(&owners[0].0, &b.0));
    }

    #[test]
    fn repeated_reads_and_shorter_branches_release_obsolete_sources() {
        let dirty = Dirty::default();
        let a = Signal::default();
        let b = Signal::default();
        let (_, sub) = Subscription::track(&dirty, Target::Label(0), || {
            a.read();
            a.read();
            b.read();
        });
        assert_eq!(sub.sources.len(), 2);
        let (_, sub) = sub.evaluate(|| {
            a.read();
            a.read();
        });
        assert!(b.enqueue().is_empty());
        assert_eq!(a.enqueue().len(), 1);
        let (_, sub) = sub.evaluate(|| ());
        assert!(sub.is_empty());
        dirty.lock().unwrap().clear();
        assert!(a.enqueue().is_empty());
    }
}
