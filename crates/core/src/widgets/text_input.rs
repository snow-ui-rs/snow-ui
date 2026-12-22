use crate::elements::Element;
use crate::object::Object;
use crate::types::WidgetId;

#[derive(Debug, Clone)]
pub struct TextInput {
    pub id: WidgetId,
    pub label: &'static str,
    pub name: &'static str,
    pub r#type: &'static str,
    pub max_len: u32,
    /// Shared live value updated by each backend as the user types.
    pub value: crate::state::State<String>,
    /// Value restored when the containing form is reset.
    pub initial_value: String,
}

impl Default for TextInput {
    fn default() -> Self {
        Self {
            id: WidgetId::new(),
            label: "",
            name: "",
            r#type: "text",
            max_len: 0,
            value: crate::state::State::default(),
            initial_value: String::new(),
        }
    }
}

impl TextInput {
    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        let value = value.into();
        self.value.set(value.clone());
        self.initial_value = value;
        self
    }
}

impl From<TextInput> for Element {
    fn from(input: TextInput) -> Self {
        Element::TextInput(input)
    }
}

impl crate::traits::IntoObject for TextInput {
    fn into_object(self) -> Object {
        Object::from(Element::from(self))
    }
}
