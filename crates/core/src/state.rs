use crate::elements::{Element, Text};
use crate::object::Object;

/// Clones share the value. Writes via set and update schedule a refresh
/// after releasing the lock. A raw borrow_mut guard does not notify.
#[derive(Debug)]
pub struct State<T> {
    inner: std::sync::Arc<std::sync::Mutex<T>>,
    signal: crate::dependency::Signal,
}

impl<T> Clone for State<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            signal: self.signal.clone(),
        }
    }
}

impl<T> State<T> {
    /// Create a new state wrapping the given value.
    pub fn new(value: T) -> Self {
        Self {
            inner: std::sync::Arc::new(std::sync::Mutex::new(value)),
            signal: Default::default(),
        }
    }

    /// Get a cloned copy of the inner value (requires `T: Clone`).
    pub fn get(&self) -> T
    where
        T: Clone,
    {
        self.borrow().clone()
    }

    /// Set the inner value.
    pub fn set(&self, value: T) {
        *self.inner.lock().unwrap() = value;
        self.signal.notify();
    }

    /// Mutate the inner value via a closure.
    pub fn update<F>(&self, f: F)
    where
        F: FnOnce(&mut T),
    {
        f(&mut *self.inner.lock().unwrap());
        self.signal.notify();
    }

    /// Borrow the inner value immutably (returns a guard).
    pub fn borrow(&self) -> std::sync::MutexGuard<'_, T> {
        self.signal.read();
        self.inner.lock().unwrap()
    }

    /// Borrow the inner value mutably (returns a guard).
    pub fn borrow_mut(&self) -> std::sync::MutexGuard<'_, T> {
        self.signal.read();
        self.inner.lock().unwrap()
    }
}

impl<T: Default> Default for State<T> {
    fn default() -> Self {
        State::new(T::default())
    }
}

// Keep a live state handle in the object tree instead of converting to a one-time snapshot.
impl<T> From<State<T>> for Object
where
    T: Clone + std::fmt::Display + Send + Sync + 'static,
{
    fn from(s: State<T>) -> Self {
        Object::from(Element::from(Text::from_state(&s)))
    }
}
