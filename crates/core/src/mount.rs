//! One region owns the platform resources between switch boundaries.
//! Replacing a branch drops its descendants, never its siblings.
use crate::dependency::{Dirty, Subscription, Target};
use crate::{Object, State, Switch, Text, TextClock};

/// Form controls keep the state handles from the mounted tree. Dropping a
/// branch releases its actions without affecting buttons in other regions.
#[derive(Clone)]
pub(crate) enum Click {
    Button(crate::WidgetId),
    Submit(std::sync::Arc<crate::Form>),
    Reset(std::sync::Arc<crate::Form>),
}

impl Click {
    pub fn form(form: &crate::Form) -> (Self, Self) {
        let form = std::sync::Arc::new(form.clone());
        (Self::Submit(form.clone()), Self::Reset(form))
    }

    pub fn dispatch(&self) {
        match self {
            Self::Button(id) => crate::trigger_click_handler(*id),
            Self::Submit(form) => form.submit(),
            Self::Reset(form) => form.reset_values(),
        }
    }
}

pub(crate) trait Platform: Default + Sized {
    type Slot;
    type Label;
    type Input;
}

pub(crate) struct Region<P: Platform> {
    pub platform: P,
    dirty: Dirty,
    untracked: std::collections::BTreeSet<usize>,
    labels: Vec<Binding<P::Label, Text>>,
    pub clocks: Vec<Binding<P::Label, TextClock>>,
    pub inputs: Vec<Binding<P::Input, State<String>>>,
    branches: Vec<Branch<P>>,
}

struct Branch<P: Platform> {
    slot: P::Slot,
    switch: Switch,
    index: usize,
    child: Region<P>,
}

pub(crate) struct Binding<H, S> {
    pub handle: H,
    pub source: S,
    value: String,
    subscription: Option<Subscription>,
}

impl<H, S> Binding<H, S> {
    pub fn new(handle: H, source: S, value: String) -> Self {
        Self {
            handle,
            source,
            value,
            subscription: None,
        }
    }

    pub fn update(&mut self, value: String, apply: impl FnOnce(&H, &str)) {
        if self.value != value {
            apply(&self.handle, &value);
            self.value = value;
        }
    }
}

impl<H> Binding<H, State<String>> {
    /// Clip the inserted portion, preserving the suffix after the edit.
    /// Return the corrected display value only when the platform needs it.
    pub fn edit(&mut self, mut value: String, max_len: u32) -> Option<&str> {
        use crate::widgets::text_input::limited;
        let overflow = limited(&value, max_len).len() != value.len();
        if overflow {
            let suffix: usize = self
                .value
                .chars()
                .rev()
                .zip(value.chars().rev())
                .take_while(|(left, right)| left == right)
                .map(|(ch, _)| ch.len_utf8())
                .sum();
            let end = value.len() - suffix;
            let used = value[end..].encode_utf16().count();
            if used >= max_len as usize {
                value = limited(&value[end..], max_len).to_owned();
            } else {
                let keep = limited(&value[..end], max_len - used as u32).len();
                value.replace_range(keep..end, "");
            }
        }
        if self.value != value || self.source.get() != value {
            self.source.set(value.clone());
            self.value = value;
        }
        overflow.then_some(self.value.as_str())
    }
}

pub(crate) trait Render<P: Platform> {
    fn replace(&mut self, slot: &P::Slot, child: Option<&Object>, region: &mut Region<P>);
    fn label(&mut self, handle: &P::Label, value: &str);
    fn input(&mut self, handle: &P::Input, value: &str);
}

impl<P: Platform> Default for Region<P> {
    fn default() -> Self {
        Self {
            platform: P::default(),
            labels: vec![],
            dirty: Default::default(),
            untracked: Default::default(),
            clocks: vec![],
            inputs: vec![],
            branches: vec![],
        }
    }
}

impl<P: Platform> Region<P> {
    pub fn branch<R>(
        &mut self,
        switch: &Switch,
        slot: P::Slot,
        build: impl FnOnce(Option<&Object>, &mut Self) -> R,
    ) -> R {
        let index = switch.active_index();
        let mut child = Self::default();
        let result = build(switch.children.get(index), &mut child);
        self.branches.push(Branch {
            slot,
            switch: switch.clone(),
            index,
            child,
        });
        result
    }

    pub fn bind_label(&mut self, handle: P::Label, text: &Text) -> &str {
        let index = self.labels.len();
        let (value, subscription) =
            Subscription::track(&self.dirty, Target::Label(index), || text.visible_text());
        if subscription.is_empty() {
            self.untracked.insert(index);
        }
        let mut binding = Binding::new(handle, text.clone(), value);
        binding.subscription = Some(subscription);
        self.labels.push(binding);
        &self.labels[index].value
    }

    pub fn bind_input(&mut self, handle: P::Input, source: &State<String>) -> &str {
        let index = self.inputs.len();
        let (value, subscription) =
            Subscription::track(&self.dirty, Target::Input(index), || source.get());
        let mut binding = Binding::new(handle, source.clone(), value);
        binding.subscription = Some(subscription);
        self.inputs.push(binding);
        &self.inputs[index].value
    }

    pub fn refresh(&mut self, renderer: &mut impl Render<P>) {
        // Drain before evaluating user closures. Concurrent writes queue another pass.
        let mut pending = std::mem::take(&mut *self.dirty.lock().unwrap());
        // Custom callbacks that use no State can still depend on external data.
        pending.extend(self.untracked.iter().copied().map(Target::Label));
        for target in pending {
            match target {
                Target::Label(index) => {
                    let binding = &mut self.labels[index];
                    let (value, subscription) = binding
                        .subscription
                        .take()
                        .expect("mounted label")
                        .evaluate(|| binding.source.visible_text());
                    if subscription.is_empty() {
                        self.untracked.insert(index);
                    } else {
                        self.untracked.remove(&index);
                    }
                    binding.subscription = Some(subscription);
                    binding.update(value, |h, v| renderer.label(h, v));
                }
                Target::Input(index) => {
                    let binding = &mut self.inputs[index];
                    binding.update(binding.source.get(), |h, v| renderer.input(h, v));
                }
            }
        }
        for branch in &mut self.branches {
            let index = branch.switch.active_index();
            if index == branch.index {
                branch.child.refresh(renderer);
            } else {
                tracing::trace!(
                    widget_id = branch.switch.id.get(),
                    previous = branch.index,
                    current = index,
                    "replacing switch branch"
                );
                branch.child = Self::default();
                renderer.replace(
                    &branch.slot,
                    branch.switch.children.get(index),
                    &mut branch.child,
                );
                branch.index = index;
            }
        }
    }

    pub fn has_pending(&self) -> bool {
        !self.dirty.lock().unwrap().is_empty()
            || self
                .branches
                .iter()
                .any(|branch| branch.child.has_pending())
    }

    pub fn has_clocks(&self) -> bool {
        !self.clocks.is_empty() || self.branches.iter().any(|b| b.child.has_clocks())
    }

    pub fn tick(&mut self, renderer: &mut impl Render<P>) {
        for binding in &mut self.clocks {
            binding.update(binding.source.visible_text(), |h, v| renderer.label(h, v));
        }
        for branch in &mut self.branches {
            branch.child.tick(renderer);
        }
    }

    pub fn find<R>(&mut self, visit: &mut impl FnMut(&mut Self) -> Option<R>) -> Option<R> {
        visit(self).or_else(|| self.branches.iter_mut().find_map(|b| b.child.find(visit)))
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{Board, TextInput};
    use masonry::app::{RenderRoot, RenderRootOptions};

    #[test]
    fn native_switch_preserves_sibling_and_discards_only_unmounted_tags() {
        let outside = TextInput::default().with_value("stable");
        let field = TextInput::default().with_value("draft");
        let mut pages = Switch {
            children: vec![field.clone().into(), TextClock::default().into()],
            ..Default::default()
        };
        let root = Object::from(Board {
            children: vec![outside.clone().into(), pages.clone().into()],
            ..Default::default()
        });
        let mut region = Region::default();
        let mut renderer = RenderRoot::new(
            root.mount_native(&mut region),
            |_| {},
            RenderRootOptions {
                default_properties: masonry::theme::default_property_set().into(),
                use_system_fonts: false,
                size_policy: Default::default(),
                size: (640, 480).into(),
                scale_factor: 1.0,
                test_font: None,
            },
        );
        let crate::object::Field::Plain(sibling, _) = region.inputs[0].handle else {
            unreachable!()
        };
        let id = renderer.get_widget_with_tag(sibling).unwrap().id();
        let crate::object::Field::Plain(first, _) = region.branches[0].child.inputs[0].handle
        else {
            unreachable!()
        };
        assert!(renderer.get_widget_with_tag(first).is_some());
        pages.switch_to(1);
        region.refresh(&mut renderer);
        assert!(region.has_clocks());
        assert!(renderer.get_widget_with_tag(first).is_none());
        assert_eq!(renderer.get_widget_with_tag(sibling).unwrap().id(), id);
        field.value.set("restored".into());
        pages.switch_to(0);
        region.refresh(&mut renderer);
        assert!(!region.has_clocks());
        let crate::object::Field::Plain(current, _) = region.branches[0].child.inputs[0].handle
        else {
            unreachable!()
        };
        assert_eq!(
            renderer
                .get_widget_with_tag(current)
                .unwrap()
                .text()
                .to_string(),
            "restored"
        );
        outside.value.set("updated".into());
        region.refresh(&mut renderer);
        assert_eq!(
            renderer
                .get_widget_with_tag(sibling)
                .unwrap()
                .text()
                .to_string(),
            "updated"
        );
    }
}

#[cfg(test)]
mod dependency_tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[derive(Default)]
    struct Recorder(Vec<(usize, String)>);

    impl Platform for Recorder {
        type Slot = ();
        type Label = usize;
        type Input = usize;
    }

    impl Render<Recorder> for Recorder {
        fn replace(&mut self, _: &(), _: Option<&Object>, _: &mut Region<Recorder>) {
            unreachable!()
        }
        fn label(&mut self, handle: &usize, value: &str) {
            self.0.push((*handle, value.into()));
        }
        fn input(&mut self, handle: &usize, value: &str) {
            self.label(handle, value);
        }
    }

    #[test]
    fn conditional_dependencies_follow_reads_and_coalesce_writes() {
        let mut region = Region::<Recorder>::default();
        let mut output = Recorder::default();
        let choose_a = State::new(true);
        let a = State::new(String::from("a"));
        let b = State::new(String::from("b"));
        let reads = Arc::new(AtomicUsize::new(0));
        let text = Text {
            state: Some(Arc::new({
                let (choose, a, b, reads) = (choose_a.clone(), a.clone(), b.clone(), reads.clone());
                move || {
                    reads.fetch_add(1, Ordering::Relaxed);
                    if choose.get() {
                        a.get()
                    } else {
                        b.borrow().clone()
                    }
                }
            })),
            ..Default::default()
        };
        assert_eq!(region.bind_label(1, &text), "a");
        region.bind_input(2, &b);
        b.set("new".into());
        region.refresh(&mut output);
        assert_eq!(reads.load(Ordering::Relaxed), 1);
        assert_eq!(output.0, [(2, "new".into())]);
        choose_a.set(false);
        b.set("final".into());
        b.set("final".into());
        region.refresh(&mut output);
        assert_eq!(reads.load(Ordering::Relaxed), 2);
        a.set("ignored".into());
        region.refresh(&mut output);
        assert_eq!(reads.load(Ordering::Relaxed), 2);
        assert_eq!(
            output.0,
            [(2, "new".into()), (1, "final".into()), (2, "final".into())]
        );
        let old_queue = region.dirty.clone();
        drop(region);
        b.set("unmounted".into());
        assert!(old_queue.lock().unwrap().is_empty());
    }
}

#[cfg(test)]
mod input_tests {
    use super::*;

    #[test]
    fn user_edits_respect_utf16_limits_without_discarding_the_suffix() {
        let state = State::new(String::from("ab"));
        let mut binding = Binding::new((), state.clone(), state.get());
        assert_eq!(binding.edit("a😀雪b".into(), 4), Some("a😀b"));
        assert_eq!(state.get(), "a😀b");
        assert_eq!(binding.edit("a😀b!".into(), 4), Some("a😀b"));
        assert_eq!(binding.edit("a😀b!".into(), 0), None);
        assert_eq!(state.get(), "a😀b!");
        assert_eq!(binding.edit("雪😀".into(), 2), Some("雪"));
    }
}
