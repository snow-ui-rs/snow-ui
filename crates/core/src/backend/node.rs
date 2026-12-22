use super::{SnowMessage, SnowUpdate};

#[derive(Clone, Debug)]
pub enum SnowNode {
    /// Retain a DSL widget whenever a plain model node would lose behavior.
    Widget(Box<crate::Object>),
    Text {
        text: String,
        id: u64,
    },
    Button {
        text: String,
        id: u64,
    },
    Row {
        children: Vec<SnowNode>,
    },
    Column {
        children: Vec<SnowNode>,
    },
    Box {
        width: f64,
        height: f64,
        children: Vec<SnowNode>,
    },
}

impl Default for SnowNode {
    fn default() -> Self {
        Self::Text {
            text: String::new(),
            id: 0,
        }
    }
}

impl SnowNode {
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

    pub fn column(children: Vec<SnowNode>) -> Self {
        Self::Column { children }
    }

    pub fn row(children: Vec<SnowNode>) -> Self {
        Self::Row { children }
    }

    pub fn find_button(&self, target_id: u64) -> Option<&SnowNode> {
        match self {
            SnowNode::Widget(_) => None,
            SnowNode::Button { id, .. } if *id == target_id => Some(self),
            SnowNode::Button { .. } => None,
            SnowNode::Row { children }
            | SnowNode::Column { children }
            | SnowNode::Box { children, .. } => children
                .iter()
                .find_map(|child| child.find_button(target_id)),
            SnowNode::Text { .. } => None,
        }
    }

    pub fn find_text(&self, target_id: u64) -> Option<&SnowNode> {
        match self {
            SnowNode::Widget(_) => None,
            SnowNode::Text { id, .. } if *id == target_id => Some(self),
            SnowNode::Text { .. } => None,
            SnowNode::Row { children }
            | SnowNode::Column { children }
            | SnowNode::Box { children, .. } => {
                children.iter().find_map(|child| child.find_text(target_id))
            }
            SnowNode::Button { .. } => None,
        }
    }

    pub fn find_button_mut(&mut self, target_id: u64) -> Option<&mut SnowNode> {
        match self {
            SnowNode::Widget(_) => None,
            SnowNode::Button { id, .. } if *id == target_id => Some(self),
            SnowNode::Button { .. } => None,
            SnowNode::Row { children }
            | SnowNode::Column { children }
            | SnowNode::Box { children, .. } => {
                for child in children.iter_mut() {
                    if let Some(found) = child.find_button_mut(target_id) {
                        return Some(found);
                    }
                }
                None
            }
            SnowNode::Text { .. } => None,
        }
    }

    pub fn set_text_by_id(&mut self, target_id: u64, text: impl Into<String>) {
        self.update_by_id(target_id, text);
    }

    fn find_text_mut(&mut self, target_id: u64) -> Option<&mut SnowNode> {
        match self {
            SnowNode::Widget(_) => None,
            SnowNode::Text { id, .. } if *id == target_id => Some(self),
            SnowNode::Text { .. } => None,
            SnowNode::Row { children }
            | SnowNode::Column { children }
            | SnowNode::Box { children, .. } => {
                for child in children.iter_mut() {
                    if let Some(found) = child.find_text_mut(target_id) {
                        return Some(found);
                    }
                }
                None
            }
            SnowNode::Button { .. } => None,
        }
    }

    pub fn set_button_text(&mut self, target_id: u64, text: impl Into<String>) {
        self.apply_update(&SnowUpdate::SetButtonText {
            id: target_id,
            text: text.into(),
        });
    }

    pub fn update_by_id(&mut self, target_id: u64, text: impl Into<String>) -> bool {
        let value = text.into();
        if target_id == 0 {
            self.apply_update(&SnowUpdate::SetText { id: 0, text: value });
            return true;
        }
        let mut updated = false;

        if let Some(SnowNode::Button { text: current, .. }) = self.find_button_mut(target_id) {
            *current = value.clone();
            updated = true;
        }
        if let Some(SnowNode::Text { text: current, .. }) = self.find_text_mut(target_id) {
            *current = value;
            updated = true;
        }

        updated
    }

    pub fn apply_update(&mut self, update: &SnowUpdate) {
        match (self, update) {
            (Self::Widget(object), _) => object.apply_update(update),
            (
                Self::Row { children } | Self::Column { children } | Self::Box { children, .. },
                _,
            ) => {
                for child in children {
                    child.apply_update(update);
                }
            }
            (
                Self::Text { id, text },
                SnowUpdate::SetText {
                    id: target,
                    text: value,
                },
            )
            | (
                Self::Button { id, text },
                SnowUpdate::SetButtonText {
                    id: target,
                    text: value,
                },
            ) if *target == 0 || *id == *target => text.clone_from(value),
            _ => {}
        }
    }

    fn key(&self) -> Option<Key> {
        match self {
            Self::Text { id, .. } if *id != 0 => Some(Key::Text(*id)),
            Self::Button { id, .. } if *id != 0 => Some(Key::Button(*id)),
            Self::Widget(object) => {
                let crate::Object::Element(element) = object.as_ref();
                Some(Key::Widget(element.id()))
            }
            _ => None,
        }
    }

    /// The snapshot determines structure. Only uniquely keyed siblings carry
    /// state across moves. Anonymous containers reconcile at the same position.
    pub fn reconcile(&self, snapshot: &SnowNode) -> SnowNode {
        match (self, snapshot) {
            (Self::Row { children: old }, Self::Row { children }) => {
                Self::row(merge_children(old, children))
            }
            (Self::Column { children: old }, Self::Column { children }) => {
                Self::column(merge_children(old, children))
            }
            (
                Self::Box { children: old, .. },
                Self::Box {
                    width,
                    height,
                    children,
                },
            ) => Self::box_(*width, *height, merge_children(old, children)),
            (Self::Text { .. } | Self::Button { .. }, _)
                if self.key().is_some() && self.key() == snapshot.key() =>
            {
                self.clone()
            }
            (Self::Widget(old), Self::Widget(new)) if self.key() == snapshot.key() => {
                let crate::Object::Element(old) = old.as_ref();
                let mut next = new.clone();
                let crate::Object::Element(new) = next.as_mut();
                match (old, new) {
                    (crate::Element::TextInput(a), crate::Element::TextInput(b)) => {
                        b.value = a.value.clone()
                    }
                    (crate::Element::Switch(a), crate::Element::Switch(b)) => {
                        b.active = a.active_index();
                        b.selection = a.selection.clone();
                    }
                    _ => {}
                }
                Self::Widget(next)
            }
            _ => snapshot.clone(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Text(u64),
    Button(u64),
    Widget(crate::WidgetId),
}

fn merge_children(old: &[SnowNode], next: &[SnowNode]) -> Vec<SnowNode> {
    use std::collections::HashMap;
    let mut by_key = HashMap::new();
    for node in old {
        if let Some(key) = node.key() {
            by_key
                .entry(key)
                .and_modify(|entry| *entry = None)
                .or_insert(Some(node));
        }
    }
    let mut counts = HashMap::new();
    for key in next.iter().filter_map(SnowNode::key) {
        *counts.entry(key).or_insert(0usize) += 1;
    }
    next.iter()
        .enumerate()
        .map(|(index, node)| {
            let previous = match node.key() {
                Some(key) if counts[&key] == 1 => by_key.get(&key).copied().flatten(),
                Some(_) => None,
                None => old.get(index),
            };
            previous.map_or_else(|| node.clone(), |prior| prior.reconcile(node))
        })
        .collect()
}

/// Compatibility spelling for a World containing a model tree.
pub type SnowWorld = crate::World<SnowNode>;

impl Default for SnowWorld {
    fn default() -> Self {
        Self::new(SnowNode::default())
    }
}

impl SnowWorld {
    pub fn new(root: SnowNode) -> Self {
        Self {
            root,
            data: Default::default(),
        }
    }

    pub fn button_ids(&self) -> Vec<u64> {
        let mut ids = Vec::new();
        Self::collect_button_ids(&self.root, &mut ids);
        ids
    }

    fn collect_button_ids(node: &SnowNode, ids: &mut Vec<u64>) {
        match node {
            SnowNode::Widget(object) => object.collect_button_ids(ids),
            SnowNode::Button { id, .. } => {
                ids.push(*id);
            }
            SnowNode::Row { children }
            | SnowNode::Column { children }
            | SnowNode::Box { children, .. } => {
                for child in children {
                    Self::collect_button_ids(child, ids);
                }
            }
            SnowNode::Text { .. } => {}
        }
    }

    pub fn apply_message(&mut self, message: &SnowMessage) {
        for update in message.to_updates() {
            self.apply_update(&update);
        }
    }

    pub fn apply_update(&mut self, update: &SnowUpdate) {
        self.root.apply_update(update);
    }

    pub fn reconcile(&mut self, snapshot: &SnowWorld) {
        self.root = self.root.reconcile(&snapshot.root);
        self.data = snapshot.data.clone();
    }
}
