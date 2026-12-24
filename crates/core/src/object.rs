//! Object trees, world state and targeted updates.
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
mod password;
use crate::layout::{Board, Card, Row};
use crate::traits::IntoObject;
use crate::widgets::Girl;
use crate::widgets::{Button, Form, Switch, Text, TextClock, TextInput};
#[cfg(not(target_arch = "wasm32"))]
use masonry::{core::NewWidget, widgets::Flex};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::{Field, Native};

#[derive(Debug, Clone)]
pub enum Object {
    Board(Board),
    Card(Card),
    Row(Row),
    Text(Text),
    TextClock(TextClock),
    Button(Button),
    Form(Form),
    TextInput(TextInput),
    Switch(Switch),
    Girl(Girl),
}

impl Object {
    /// Return the stable identity assigned to this rendered widget.
    pub fn id(&self) -> crate::types::WidgetId {
        match self {
            Self::Board(widget) => widget.id,
            Self::Card(widget) => widget.id,
            Self::Row(widget) => widget.id,
            Self::Text(widget) => widget.id,
            Self::TextClock(widget) => widget.id,
            Self::Button(widget) => widget.id,
            Self::Form(widget) => widget.id,
            Self::TextInput(widget) => widget.id,
            Self::Switch(widget) => widget.id,
            Self::Girl(widget) => widget.id,
        }
    }
}

/// The application tree and its shared data.
#[derive(Debug, Clone)]
pub struct World {
    pub root: Object,
    pub data: crate::Data,
}

impl World {
    pub fn new(root: impl Into<Object>) -> Self {
        Self {
            root: root.into(),
            data: Default::default(),
        }
    }

    /// Replace a label, including in inactive branches. None selects all labels.
    pub fn set_text(&mut self, target: Option<crate::WidgetId>, text: impl AsRef<str>) {
        self.root.visit_mut(&mut |element| {
            if let Object::Text(label) = element
                && target.is_none_or(|id| id == label.id)
            {
                label.set_text(text.as_ref());
            }
        });
    }

    /// Replace a button caption. None selects all buttons, including form controls.
    pub fn set_button_text(&mut self, target: Option<crate::WidgetId>, text: impl AsRef<str>) {
        let set = |button: &mut crate::Button| {
            if target.is_none_or(|id| id == button.id) {
                button.set_text(text.as_ref());
            }
        };
        self.root.visit_mut(&mut |element| match element {
            Object::Button(button) => set(button),
            Object::Form(form) => {
                set(&mut form.submit_button);
                set(&mut form.reset_button);
            }
            _ => {}
        });
    }

    /// Adopt a new tree while retaining application data and matching control state.
    pub fn reconcile(&mut self, root: impl Into<Object>) {
        let mut next = root.into();
        next.restore(&self.root);
        self.root = next;
    }
}

impl Object {
    fn visit_mut(&mut self, visit: &mut impl FnMut(&mut Object)) {
        visit(self);
        let children = match self {
            Object::Board(w) => &mut w.children,
            Object::Row(w) => &mut w.children,
            Object::Card(w) => &mut w.children,
            Object::Switch(w) => &mut w.children,
            Object::Form(w) => &mut w.children,
            _ => return,
        };
        for child in children {
            child.visit_mut(visit);
        }
    }

    // A freshly constructed root container may still hold keyed children.
    fn restore(&mut self, previous: &Self) {
        let same = self.id() == previous.id();
        let (children, old_children) = match (self, previous) {
            (Object::Board(a), Object::Board(b)) => (&mut a.children, &b.children),
            (Object::Row(a), Object::Row(b)) => (&mut a.children, &b.children),
            (Object::Card(a), Object::Card(b)) => (&mut a.children, &b.children),
            (Object::Form(a), Object::Form(b)) => {
                for (new, old) in [
                    (&mut a.submit_button, &b.submit_button),
                    (&mut a.reset_button, &b.reset_button),
                ] {
                    if new.id == old.id {
                        new.text = old.text.clone();
                    }
                }
                (&mut a.children, &b.children)
            }
            (Object::Switch(a), Object::Switch(b)) => {
                if same {
                    a.restore_selection(b);
                }
                (&mut a.children, &b.children)
            }
            (Object::TextInput(a), Object::TextInput(b)) if same => {
                a.value = b.value.clone();
                return;
            }
            (Object::Text(a), Object::Text(b))
                if same && a.state.is_none() && b.state.is_none() =>
            {
                a.text = b.text.clone();
                return;
            }
            (Object::Button(a), Object::Button(b)) if same => {
                a.text = b.text.clone();
                return;
            }
            _ => return,
        };
        // Duplicate sibling IDs on either side cannot identify a unique owner.
        let mut index = std::collections::HashMap::with_capacity(old_children.len());
        for child in old_children {
            index
                .entry(child.id())
                .and_modify(|entry| *entry = None)
                .or_insert(Some((child, 0usize)));
        }
        for child in children.iter() {
            if let Some(Some((_, count))) = index.get_mut(&child.id()) {
                *count += 1;
            }
        }
        for child in children {
            if let Some(Some((old, 1))) = index.get(&child.id()) {
                child.restore(old);
            }
        }
    }
}

impl World {
    /// Build a native snapshot. Use launch for live updates and event handling.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn into_masonry_widget(&self) -> NewWidget<Flex> {
        self.root.mount_native(&mut Default::default())
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new(Board::default())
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
