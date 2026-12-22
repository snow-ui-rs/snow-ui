use crate::elements::Element;
use crate::object::Object;
use crate::types::{HAlign, WidgetId};

#[derive(Debug, Clone)]
pub struct Card {
    pub id: WidgetId,
    pub h_align: HAlign,
    pub children: Vec<Object>,
}

impl Default for Card {
    fn default() -> Self {
        Self {
            id: WidgetId::new(),
            h_align: HAlign::Left,
            children: vec![],
        }
    }
}

impl From<Card> for Element {
    fn from(card: Card) -> Self {
        Element::Card(card)
    }
}
