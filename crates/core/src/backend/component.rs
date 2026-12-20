use super::SnowNode;
use crate::{Object, World};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub enum SnowComponent {
    Text {
        text: String,
        id: u64,
    },
    Button {
        text: String,
        id: u64,
    },
    Row {
        children: Vec<SnowComponent>,
    },
    Column {
        children: Vec<SnowComponent>,
    },
    Box {
        width: f64,
        height: f64,
        children: Vec<SnowComponent>,
    },
}

#[derive(Clone, Debug)]
pub struct SnowComponentInstance {
    pub id: u64,
    pub component: SnowComponent,
    pub state: HashMap<u64, String>,
}

impl Default for SnowComponent {
    fn default() -> Self {
        Self::Text {
            text: String::new(),
            id: 0,
        }
    }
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

    fn collect_state(component: &SnowComponent, state: &mut HashMap<u64, String>) {
        match component {
            SnowComponent::Text { text, id } | SnowComponent::Button { text, id } => {
                state.insert(*id, text.clone());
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

    pub fn update_text(&mut self, id: u64, text: impl Into<String>) {
        self.state.insert(id, text.into());
    }

    pub fn bind_state(&mut self) -> SnowNode {
        let mut node = self.component.clone().into_node();
        for (id, text) in &self.state {
            node.set_text_by_id(*id, text.clone());
        }
        node
    }

    pub fn into_object(mut self) -> Object {
        self.bind_state().into()
    }

    pub fn into_world(self) -> World {
        World {
            root: self.into_object(),
            data: crate::data::Data::default(),
        }
    }
}

impl SnowComponent {
    pub fn into_object(self) -> Object {
        self.into_node().into()
    }

    pub fn text(id: u64, text: impl Into<String>) -> Self {
        Self::Text {
            id,
            text: text.into(),
        }
    }

    pub fn button(id: u64, text: impl Into<String>) -> Self {
        Self::Button {
            id,
            text: text.into(),
        }
    }

    pub fn row(children: Vec<SnowComponent>) -> Self {
        Self::Row { children }
    }

    pub fn column(children: Vec<SnowComponent>) -> Self {
        Self::Column { children }
    }

    pub fn box_(width: f64, height: f64, children: Vec<SnowComponent>) -> Self {
        Self::Box {
            width,
            height,
            children,
        }
    }

    pub fn into_node(self) -> SnowNode {
        match self {
            SnowComponent::Text { text, id } => SnowNode::Text { text, id },
            SnowComponent::Button { text, id } => SnowNode::Button { text, id },
            SnowComponent::Row { children } => SnowNode::Row {
                children: children.into_iter().map(SnowComponent::into_node).collect(),
            },
            SnowComponent::Column { children } => SnowNode::Column {
                children: children.into_iter().map(SnowComponent::into_node).collect(),
            },
            SnowComponent::Box {
                width,
                height,
                children,
            } => SnowNode::Box {
                width,
                height,
                children: children.into_iter().map(SnowComponent::into_node).collect(),
            },
        }
    }

    pub fn into_world(self) -> World {
        World {
            root: self.into_object(),
            data: crate::data::Data::default(),
        }
    }
}
