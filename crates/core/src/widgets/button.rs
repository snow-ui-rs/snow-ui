use crate::elements::Element;
use crate::object::Object;
use crate::types::WidgetId;

#[derive(Debug, Clone)]
pub struct Button {
    pub text: std::sync::Arc<str>,
    pub id: WidgetId,
}

impl Default for Button {
    fn default() -> Self {
        Self {
            text: Default::default(),
            id: WidgetId::new(),
        }
    }
}

impl Button {
    pub fn new(text: impl Into<std::sync::Arc<str>>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into().into();
    }
}

impl From<Button> for Element {
    fn from(button: Button) -> Self {
        Element::Button(button)
    }
}

impl crate::traits::IntoObject for Button {
    fn into_object(self) -> Object {
        Object::from(Element::from(self))
    }
}
