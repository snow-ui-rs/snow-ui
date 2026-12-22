//! Headless bindings using the same dependency tracking and refresh as both UIs.
use crate::mount::{Platform, Region, Render};
use crate::{Object, State, Text};

#[derive(Default)]
struct Counter(usize);

impl Platform for Counter {
    type Label = ();
    type Input = ();
    type Slot = ();
}

impl Render<Counter> for Counter {
    fn label(&mut self, _: &(), _: &str) {
        self.0 += 1;
    }
    fn input(&mut self, _: &(), _: &str) {
        unreachable!()
    }
    fn replace(&mut self, _: &(), _: Option<&Object>, _: &mut Region<Counter>) {
        unreachable!()
    }
}

#[derive(Default)]
pub struct Bindings(Region<Counter>);

impl Bindings {
    pub fn bind(&mut self, state: &State<u64>) {
        self.0.bind_label((), &Text::from_state(state));
    }

    pub fn refresh(&mut self) -> usize {
        let mut counter = Counter::default();
        self.0.refresh(&mut counter);
        counter.0
    }
}
