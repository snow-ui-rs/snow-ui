use super::{SnowMessage, SnowNode, SnowUpdate};
use crate::{Object, World};
use std::collections::HashMap;

/// Compatibility names for the shared node and instance types.
pub use super::SnowNode as SnowComponent;
pub use SnowComponentInstance as SnowView;

#[derive(Clone, Debug, Default)]
pub struct SnowComponentInstance {
    pub id: u64,
    pub component: SnowComponent,
    pub state: HashMap<u64, String>,
}

impl SnowComponentInstance {
    pub fn new(component: SnowComponent) -> Self {
        let mut state = HashMap::new();
        Self::collect_state(&component, &mut state);
        Self {
            id: 0,
            component,
            state,
        }
    }

    pub(super) fn collect_state(component: &SnowComponent, state: &mut HashMap<u64, String>) {
        match component {
            SnowComponent::Widget(_) => {}
            SnowComponent::Text { text, id } | SnowComponent::Button { text, id } => {
                if *id != 0 {
                    state.insert(*id, text.clone());
                }
            }
            SnowComponent::Row { children }
            | SnowComponent::Column { children }
            | SnowComponent::Box { children, .. } => {
                for child in children {
                    Self::collect_state(child, state);
                }
            }
        }
    }

    pub fn set_text(&mut self, id: u64, text: impl Into<String>) {
        if id == 0 {
            self.apply_update(&SnowUpdate::SetText {
                id,
                text: text.into(),
            });
            return;
        }
        let text = text.into();
        self.component.set_text_by_id(id, text.clone());
        self.state.insert(id, text);
    }

    pub fn apply_update(&mut self, update: &SnowUpdate) {
        if matches!(
            update,
            SnowUpdate::SetText { id: 0, .. } | SnowUpdate::SetButtonText { id: 0, .. }
        ) {
            self.component.bind_values(&self.state);
        }
        self.component.apply_update(update);
        match update {
            SnowUpdate::SetText { id, .. } | SnowUpdate::SetButtonText { id, .. } if *id == 0 => {
                Self::collect_state(&self.component, &mut self.state);
            }
            SnowUpdate::SetText { id, text } if self.component.find_text(*id).is_some() => {
                self.state.insert(*id, text.clone());
            }
            SnowUpdate::SetButtonText { id, text } if self.component.find_button(*id).is_some() => {
                self.state.insert(*id, text.clone());
            }
            _ => {}
        }
    }

    pub fn apply_message(&mut self, message: &SnowMessage) {
        for update in message.to_updates() {
            self.apply_update(&update);
        }
    }

    pub fn update_text(&mut self, id: u64, text: impl Into<String>) {
        self.set_text(id, text);
    }

    pub fn update_button_text(&mut self, id: u64, text: impl Into<String>) {
        self.apply_update(&SnowUpdate::SetButtonText {
            id,
            text: text.into(),
        });
    }

    pub fn bind_state_to_node(&self) -> SnowNode {
        let mut node = self.component.clone();
        node.bind_values(&self.state);
        node
    }

    pub fn bind_state(&self) -> SnowNode {
        self.bind_state_to_node()
    }

    pub fn into_node(mut self) -> SnowNode {
        self.component.bind_values(&self.state);
        self.component
    }

    pub fn into_object(self) -> Object {
        self.into_node().into()
    }

    pub fn into_world(self) -> World {
        self.into_node().into_world()
    }
}

impl SnowNode {
    fn bind_values(&mut self, state: &HashMap<u64, String>) {
        match self {
            Self::Text { id, text } | Self::Button { id, text } => {
                if *id != 0
                    && let Some(value) = state.get(id)
                {
                    text.clone_from(value);
                }
            }
            Self::Row { children } | Self::Column { children } | Self::Box { children, .. } => {
                for child in children {
                    child.bind_values(state);
                }
            }
            Self::Widget(_) => {}
        }
    }

    pub fn into_object(self) -> Object {
        self.into()
    }

    pub fn into_node(self) -> Self {
        self
    }

    pub fn box_(width: f64, height: f64, children: Vec<SnowComponent>) -> Self {
        Self::Box {
            width,
            height,
            children,
        }
    }

    pub fn into_world(self) -> World {
        World {
            root: self.into_object(),
            data: crate::data::Data::default(),
        }
    }
}
