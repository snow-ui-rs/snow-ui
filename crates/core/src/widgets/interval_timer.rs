use std::sync::{Arc, Mutex};

use crate::object::Object;
use crate::types::WidgetId;

#[derive(Debug, Clone)]
pub struct IntervalTimer<E> {
    pub id: WidgetId,
    pub interval: std::time::Duration,
    timer: Arc<Mutex<Option<crate::runtime::Interval>>>,
    _marker: std::marker::PhantomData<E>,
}

impl<E> IntervalTimer<E> {
    pub fn from_interval(interval: std::time::Duration) -> Self {
        Self {
            id: WidgetId::new(),
            interval,
            timer: Default::default(),
            _marker: std::marker::PhantomData,
        }
    }
}

impl<E> Default for IntervalTimer<E> {
    fn default() -> Self {
        Self::from_interval(std::time::Duration::ZERO)
    }
}

impl<E> IntervalTimer<E>
where
    E: crate::traits::Message + Default + Send + Sync + 'static,
{
    /// Start once across all clones. During launch the builder may consume the
    /// widget, so the launch scope also owns the timer until the UI exits.
    pub fn start(&self) {
        let mut current = self.timer.lock().unwrap();
        if self.interval.is_zero() || current.is_some() {
            return;
        }
        *current = Some(crate::runtime::interval(self.interval, || {
            crate::event_bus().send(E::default())
        }));
        let timer = self.timer.clone();
        crate::launch_scope::on_exit(move || {
            timer.lock().unwrap().take();
        });
    }

    /// Stop all clones of this timer. Calling start again creates a fresh interval.
    pub fn stop(&self) {
        self.timer.lock().unwrap().take();
    }
}

impl<E> crate::traits::IntoObject for IntervalTimer<E> {
    fn into_object(self) -> Object {
        let mut text = crate::widgets::Text::default();
        text.id = self.id;
        Object::from(crate::elements::Element::from(text))
    }
}

#[cfg(test)]
mod tests {
    use super::IntervalTimer;

    #[test]
    fn interval_timer_starts_only_once() {
        #[derive(Clone, Default)]
        struct Tick;
        impl crate::traits::Message for Tick {}

        let timer = IntervalTimer::<Tick>::from_interval(std::time::Duration::from_millis(10));
        timer.start();
        let clone = timer.clone();
        clone.start();
        assert!(timer.timer.lock().unwrap().is_some());
        clone.stop();
        assert!(timer.timer.lock().unwrap().is_none());
        timer.start();
        assert!(clone.timer.lock().unwrap().is_some());
    }

    #[test]
    fn zero_interval_timer_does_not_start() {
        #[derive(Clone, Default)]
        struct Tick;
        impl crate::traits::Message for Tick {}

        let timer = IntervalTimer::<Tick>::default();
        timer.start();
        assert!(timer.timer.lock().unwrap().is_none());
    }

    #[test]
    fn launch_owns_consumed_timer_until_exit() {
        #[derive(Default)]
        struct Tick;
        impl crate::traits::Message for Tick {}
        let (weak, scope) = crate::launch_scope::LaunchScope::build(|| {
            let timer = IntervalTimer::<Tick>::from_interval(std::time::Duration::from_secs(60));
            timer.start();
            std::sync::Arc::downgrade(&timer.timer)
        });
        assert!(weak.upgrade().unwrap().lock().unwrap().is_some());
        drop(scope);
        assert!(weak.upgrade().is_none());
    }
}
