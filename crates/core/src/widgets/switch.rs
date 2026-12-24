use crate::elements::Element;
use crate::object::Object;
use crate::types::WidgetId;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct Switch {
    pub id: WidgetId,
    pub children: Vec<Object>,
    /// Initial branch. Use switch_to after construction to update all clones.
    pub active: usize,
    #[doc(hidden)]
    pub selection: Arc<Mutex<Option<(WidgetId, usize)>>>,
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
        self.active = idx.min(self.children.len().saturating_sub(1));
        *self.selection.lock().unwrap() = self.key_at(self.active);
        crate::request_render_refresh_for_active_window();
    }

    fn key_at(&self, index: usize) -> Option<(WidgetId, usize)> {
        self.children.get(index).map(|page| (page.id(), index))
    }

    fn resolve(&self, selection: Option<(WidgetId, usize)>) -> usize {
        let Some((id, index)) = selection else {
            return self.active.min(self.children.len().saturating_sub(1));
        };
        if self.key_at(index) == selection {
            return index;
        }
        self.unique_index(id)
            .unwrap_or_else(|| index.min(self.children.len().saturating_sub(1)))
    }

    fn unique_index(&self, id: WidgetId) -> Option<usize> {
        let mut matches = self
            .children
            .iter()
            .enumerate()
            .filter_map(|(index, page)| (page.id() == id).then_some(index));
        let index = matches.next()?;
        matches.next().is_none().then_some(index)
    }

    pub fn active_index(&self) -> usize {
        self.resolve(*self.selection.lock().unwrap())
    }

    /// Keep clones with different page orders linked by identity. If the page
    /// disappeared or was ambiguous, select the nearest valid old position.
    pub(crate) fn restore_selection(&mut self, old: &Self) {
        self.selection = old.selection.clone();
        let mut shared = self.selection.lock().unwrap();
        let index = old.resolve(*shared);
        self.active = old
            .children
            .get(index)
            .filter(|page| old.unique_index(page.id()).is_some())
            .and_then(|page| self.unique_index(page.id()))
            .unwrap_or_else(|| index.min(self.children.len().saturating_sub(1)));
        *shared = self.key_at(self.active);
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
