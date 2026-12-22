//! Object trees, world state and targeted updates.
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
mod password;
use crate::elements::{Element, Text, TextClock};
use crate::layout::{Board, Card, Row};
use crate::traits::IntoObject;
use crate::widgets::Girl;
#[cfg(not(target_arch = "wasm32"))]
use masonry::{core::NewWidget, widgets::Flex};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::{Field, Native};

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
            if let Element::Text(label) = element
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
            Element::Button(button) => set(button),
            Element::Form(form) => {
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
    pub fn id(&self) -> crate::WidgetId {
        let Self::Element(element) = self;
        element.id()
    }

    fn visit_mut(&mut self, visit: &mut impl FnMut(&mut Element)) {
        let Self::Element(element) = self;
        visit(element);
        let children = match element {
            Element::Board(w) => &mut w.children,
            Element::Row(w) => &mut w.children,
            Element::Card(w) => &mut w.children,
            Element::Switch(w) => &mut w.children,
            Element::Form(w) => &mut w.children,
            _ => return,
        };
        for child in children {
            child.visit_mut(visit);
        }
    }

    // A freshly constructed root container may still hold keyed children.
    fn restore(&mut self, previous: &Self) {
        let same = self.id() == previous.id();
        let (Self::Element(next), Self::Element(old)) = (self, previous);
        let (children, old_children) = match (next, old) {
            (Element::Board(a), Element::Board(b)) => (&mut a.children, &b.children),
            (Element::Row(a), Element::Row(b)) => (&mut a.children, &b.children),
            (Element::Card(a), Element::Card(b)) => (&mut a.children, &b.children),
            (Element::Form(a), Element::Form(b)) => {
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
            (Element::Switch(a), Element::Switch(b)) => {
                if same {
                    a.active = b.active_index();
                    a.selection = b.selection.clone();
                }
                (&mut a.children, &b.children)
            }
            (Element::TextInput(a), Element::TextInput(b)) if same => {
                a.value = b.value.clone();
                return;
            }
            (Element::Text(a), Element::Text(b))
                if same && a.state.is_none() && b.state.is_none() =>
            {
                a.text = b.text.clone();
                return;
            }
            (Element::Button(a), Element::Button(b)) if same => {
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
