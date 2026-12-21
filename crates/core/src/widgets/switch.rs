#[cfg(not(target_arch = "wasm32"))]
use masonry::core::NewWidget;
#[cfg(not(target_arch = "wasm32"))]
use masonry::widgets::Flex;

use crate::elements::Element;
use crate::object::Object;
use crate::types::WidgetId;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Debug, Clone)]
pub struct Switch {
    pub id: WidgetId,
    pub children: Vec<Object>,
    /// Initial branch. Use switch_to after construction to update all clones.
    pub active: usize,
    #[doc(hidden)]
    pub selection: Arc<OnceLock<AtomicUsize>>,
}

impl Default for Switch {
    fn default() -> Self {
        Self {
            id: WidgetId::new(),
            children: Vec::new(),
            active: 0,
            selection: Default::default(),
        }
    }
}

impl Switch {
    pub fn switch_to(&mut self, idx: usize) {
        let active = if self.children.is_empty() {
            0
        } else {
            idx.min(self.children.len() - 1)
        };
        self.active = active;
        self.selection
            .get_or_init(|| AtomicUsize::new(active))
            .store(active, Ordering::Relaxed);
        crate::request_render_refresh_for_active_window();
    }

    pub fn active_index(&self) -> usize {
        self.selection
            .get()
            .map_or(self.active, |index| index.load(Ordering::Relaxed))
            .min(self.children.len().saturating_sub(1))
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn into_masonry_widget(&self) -> NewWidget<Flex> {
        let mut column = Flex::column();
        if let Some(child) = self.children.get(
            self.active_index()
                .min(self.children.len().saturating_sub(1)),
        ) {
            column = crate::object::add_masonry_child(column, child, child.into_masonry_widget());
        }
        NewWidget::new(column)
    }
}

impl From<Switch> for Element {
    fn from(switch: Switch) -> Self {
        Element::Switch(switch)
    }
}

impl crate::traits::IntoObject for Switch {
    fn into_object(self) -> Object {
        Object::from(Element::from(self))
    }
}

#[cfg(test)]
mod tests {
    use super::Switch;
    use crate::elements::Text;
    use crate::object::Object;

    #[test]
    fn cloned_switches_share_active_selection() {
        let mut switch = Switch {
            children: vec![
                Object::from(Text {
                    text: "first".into(),
                    ..Text::default()
                }),
                Object::from(Text {
                    text: "second".into(),
                    ..Text::default()
                }),
            ],
            active: 0,
            ..Switch::default()
        };
        let clone = switch.clone();

        switch.switch_to(1);

        assert_eq!(clone.active_index(), 1);
    }
}
