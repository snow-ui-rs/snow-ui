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
        let value = text.into();
        if let Some(SnowNode::Button { text: current, .. }) = self.find_button_mut(target_id) {
            *current = value.clone();
        }
        if let Some(SnowNode::Text { text: current, .. }) = self.find_text_mut(target_id) {
            *current = value;
        }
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
        self.set_text_by_id(target_id, text);
    }

    pub fn update_by_id(&mut self, target_id: u64, text: impl Into<String>) -> bool {
        let value = text.into();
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

    pub fn reconcile(&self, snapshot: &SnowNode) -> SnowNode {
        match (self, snapshot) {
            (SnowNode::Text { id: left_id, .. }, SnowNode::Text { id: right_id, .. })
                if left_id == right_id =>
            {
                self.clone()
            }
            (SnowNode::Button { id: left_id, .. }, SnowNode::Button { id: right_id, .. })
                if left_id == right_id =>
            {
                self.clone()
            }
            (
                SnowNode::Row {
                    children: left_children,
                },
                SnowNode::Row {
                    children: right_children,
                },
            ) => {
                let mut merged = Vec::with_capacity(right_children.len());
                for (left, right) in left_children.iter().zip(right_children.iter()) {
                    merged.push(left.reconcile(right));
                }
                for extra in right_children.iter().skip(left_children.len()) {
                    merged.push(extra.clone());
                }
                SnowNode::Row { children: merged }
            }
            (
                SnowNode::Column {
                    children: left_children,
                },
                SnowNode::Column {
                    children: right_children,
                },
            ) => {
                let mut merged = Vec::with_capacity(right_children.len());
                for (left, right) in left_children.iter().zip(right_children.iter()) {
                    merged.push(left.reconcile(right));
                }
                for extra in right_children.iter().skip(left_children.len()) {
                    merged.push(extra.clone());
                }
                SnowNode::Column { children: merged }
            }
            (
                SnowNode::Box {
                    width: _,
                    height: _,
                    children: left_children,
                },
                SnowNode::Box {
                    width,
                    height,
                    children: right_children,
                },
            ) => {
                let mut merged = Vec::with_capacity(right_children.len());
                for (left, right) in left_children.iter().zip(right_children.iter()) {
                    merged.push(left.reconcile(right));
                }
                for extra in right_children.iter().skip(left_children.len()) {
                    merged.push(extra.clone());
                }
                SnowNode::Box {
                    width: *width,
                    height: *height,
                    children: merged,
                }
            }
            _ => snapshot.clone(),
        }
    }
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
