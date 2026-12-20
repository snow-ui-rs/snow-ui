//! One region owns the platform resources between switch boundaries.
//! Replacing a branch drops its descendants, never its siblings.
use crate::{Object, State, Switch, Text, TextClock};

pub(crate) trait Platform: Default + Sized {
    type Slot;
    type Label;
    type Input;
}

pub(crate) struct Region<P: Platform> {
    pub platform: P,
    pub labels: Vec<Binding<P::Label, Text>>,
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
}

impl<H, S> Binding<H, S> {
    pub fn new(handle: H, source: S, value: String) -> Self {
        Self {
            handle,
            source,
            value,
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
    pub fn edit(&mut self, value: String) {
        self.source.set(value.clone());
        self.value = value;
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

    pub fn refresh(&mut self, renderer: &mut impl Render<P>) {
        for binding in &mut self.labels {
            binding.update(binding.source.visible_text(), |h, v| renderer.label(h, v));
        }
        for binding in &mut self.inputs {
            binding.update(binding.source.get(), |h, v| renderer.input(h, v));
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
        let sibling = region.inputs[0].handle;
        let id = renderer.get_widget_with_tag(sibling).unwrap().id();
        let first = region.branches[0].child.inputs[0].handle;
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
        let current = region.branches[0].child.inputs[0].handle;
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
