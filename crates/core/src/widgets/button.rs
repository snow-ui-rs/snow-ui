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

impl crate::traits::IntoObject for Button {
    fn into_object(self) -> crate::Object {
        crate::Object::Button(self)
    }
}
