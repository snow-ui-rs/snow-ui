//! Object trees, world state and targeted updates.
#[cfg(not(target_arch = "wasm32"))]
mod metadata;
#[cfg(not(target_arch = "wasm32"))]
mod native;
use crate::elements::{Element, Text, TextClock};
use crate::layout::{Board, Card, Row};
use crate::traits::IntoObject;
use crate::widgets::Girl;
#[cfg(not(target_arch = "wasm32"))]
use masonry::{core::NewWidget, widgets::Flex};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::{Native, add_masonry_child};

#[derive(Clone)]
pub enum Object {
    Element(Element),
}

impl std::fmt::Debug for Object {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Element(v) => f.debug_tuple("Element").field(v).finish(),
        }
    }
}

impl Object {
    pub fn update_text_recursive(&mut self, text: impl Into<String>) {
        self.apply_update(&crate::SnowUpdate::SetText {
            id: 0,
            text: text.into(),
        });
    }

    pub fn update_button_text_recursive(&mut self, text: impl Into<String>) {
        self.apply_update(&crate::SnowUpdate::SetButtonText {
            id: 0,
            text: text.into(),
        });
    }

    /// Nonzero IDs address individual controls, including inactive branches.
    /// Zero retains the original recursive update behavior.
    pub fn apply_update(&mut self, update: &crate::SnowUpdate) {
        use crate::SnowUpdate::{SetButtonText, SetText};
        let Object::Element(element) = self;
        let children = match element {
            Element::Board(board) => &mut board.children,
            Element::Card(card) => &mut card.children,
            Element::Row(row) => &mut row.children,
            Element::Switch(switch) => &mut switch.children,
            Element::Form(form) => {
                if let SetButtonText { id, text } = update {
                    for button in [&mut form.submit_button, &mut form.reset_button] {
                        if *id == button.id.update_id() {
                            button.set_text(text);
                        }
                    }
                }
                &mut form.children
            }
            Element::Text(label) => {
                if let SetText { id, text } = update
                    && (*id == 0 || *id == label.id.update_id())
                {
                    label.set_text(text);
                }
                return;
            }
            Element::Button(button) => {
                if let SetButtonText { id, text } = update
                    && (*id == 0 || *id == button.id.update_id())
                {
                    button.set_text(text);
                }
                return;
            }
            _ => return,
        };
        for child in children {
            child.apply_update(update);
        }
    }

    pub fn apply_message(&mut self, message: &crate::backend::SnowMessage) {
        for update in message.to_updates() {
            self.apply_update(&update);
        }
    }
}

/// A root tree and its shared application data. The DSL uses Object by default.
#[derive(Debug, Clone)]
pub struct World<Root = Object> {
    pub root: Root,
    pub data: crate::data::Data,
}

impl Object {
    pub(crate) fn collect_button_ids(&self, ids: &mut Vec<u64>) {
        let Object::Element(element) = self;
        let children = match element {
            Element::Button(button) => return ids.push(button.id.update_id()),
            Element::Board(board) => &board.children,
            Element::Card(card) => &card.children,
            Element::Row(row) => &row.children,
            Element::Form(form) => {
                for child in &form.children {
                    child.collect_button_ids(ids);
                }
                ids.extend([
                    form.submit_button.id.update_id(),
                    form.reset_button.id.update_id(),
                ]);
                return;
            }
            Element::Switch(switch) => {
                if let Some(child) = switch.children.get(switch.active_index()) {
                    child.collect_button_ids(ids);
                }
                return;
            }
            _ => return,
        };
        for child in children {
            child.collect_button_ids(ids);
        }
    }

    pub fn has_text_clock(&self) -> bool {
        match self {
            Object::Element(Element::TextClock(_)) => true,
            Object::Element(Element::Board(board)) => {
                board.children.iter().any(Object::has_text_clock)
            }
            Object::Element(Element::Card(card)) => {
                card.children.iter().any(Object::has_text_clock)
            }
            Object::Element(Element::Row(row)) => row.children.iter().any(Object::has_text_clock),
            Object::Element(Element::Form(form)) => {
                form.children.iter().any(Object::has_text_clock)
            }
            Object::Element(Element::Switch(switch_)) => {
                switch_.children.iter().any(Object::has_text_clock)
            }
            Object::Element(
                Element::Text(_) | Element::Button(_) | Element::TextInput(_) | Element::Girl(_),
            ) => false,
        }
    }

    pub fn switch_active_indices(&self, indices: &mut Vec<usize>) {
        match self {
            Object::Element(Element::Switch(switch_)) => {
                indices.push(switch_.active_index());
                for child in &switch_.children {
                    child.switch_active_indices(indices);
                }
            }
            Object::Element(Element::Board(board)) => {
                for child in &board.children {
                    child.switch_active_indices(indices);
                }
            }
            Object::Element(Element::Card(card)) => {
                for child in &card.children {
                    child.switch_active_indices(indices);
                }
            }
            Object::Element(Element::Row(row)) => {
                for child in &row.children {
                    child.switch_active_indices(indices);
                }
            }
            Object::Element(Element::Form(form)) => {
                for child in &form.children {
                    child.switch_active_indices(indices);
                }
            }
            Object::Element(
                Element::Text(_)
                | Element::TextClock(_)
                | Element::Button(_)
                | Element::TextInput(_)
                | Element::Girl(_),
            ) => {}
        }
    }
}

impl World {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn into_masonry_widget(&self) -> NewWidget<Flex> {
        self.root.into_masonry_widget()
    }

    pub fn button_ids(&self) -> Vec<u64> {
        let mut ids = Vec::new();
        self.root.collect_button_ids(&mut ids);
        ids
    }

    pub fn apply_update(&mut self, update: &crate::backend::SnowUpdate) {
        self.root.apply_update(update);
    }

    pub fn apply_message(&mut self, message: &crate::backend::SnowMessage) {
        self.root.apply_message(message);
    }
}

impl Default for World {
    fn default() -> Self {
        Self {
            root: Object::from(Element::from(Board::default())),
            data: crate::data::Data::default(),
        }
    }
}

impl From<Board> for Object {
    fn from(b: Board) -> Self {
        Object::from(Element::from(b))
    }
}

impl From<Girl> for Object {
    fn from(g: Girl) -> Self {
        Object::from(Element::from(g))
    }
}

impl From<Card> for Object {
    fn from(c: Card) -> Self {
        Object::from(Element::from(c))
    }
}

impl From<Row> for Object {
    fn from(r: Row) -> Self {
        Object::from(Element::from(r))
    }
}

impl From<Element> for Object {
    fn from(e: Element) -> Self {
        Object::Element(e)
    }
}

impl From<Text> for Object {
    fn from(t: Text) -> Self {
        // Convert Text -> Element (via `From<Text> for Element`) and wrap into Object::Element
        Object::Element(t.into())
    }
}

impl From<TextClock> for Object {
    fn from(t: TextClock) -> Self {
        // Convert TextClock -> Element and wrap into Object::Element
        Object::Element(t.into())
    }
}

impl From<u128> for Object {
    fn from(n: u128) -> Self {
        n.to_string().into()
    }
}

impl From<&str> for Object {
    fn from(text: &str) -> Self {
        Text {
            text: text.into(),
            ..Text::default()
        }
        .into()
    }
}

impl From<String> for Object {
    fn from(text: String) -> Self {
        Text {
            text: text.into(),
            ..Text::default()
        }
        .into()
    }
}

impl<T: IntoObject> From<T> for Object {
    fn from(t: T) -> Self {
        t.into_object()
    }
}
