use crate::elements::Element;
use crate::object::Object;
use crate::types::WidgetId;

#[derive(Clone)]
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

impl TextInput {
    pub(crate) fn is_password(&self) -> bool {
        self.r#type.eq_ignore_ascii_case("password")
    }
}

// HTML maxlength counts UTF-16 code units. Never split a scalar at the limit.
pub(crate) fn limited(text: &str, max_len: u32) -> &str {
    if max_len == 0 {
        return text;
    }
    let mut remaining = max_len as usize;
    for (byte, ch) in text.char_indices() {
        if ch.len_utf16() > remaining {
            return &text[..byte];
        }
        remaining -= ch.len_utf16();
    }
    text
}

impl std::fmt::Debug for TextInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut field = f.debug_struct("TextInput");
        field
            .field("id", &self.id)
            .field("label", &self.label)
            .field("name", &self.name)
            .field("type", &self.r#type)
            .field("max_len", &self.max_len);
        if self.is_password() {
            field
                .field("value", &"[redacted]")
                .field("initial_value", &"[redacted]");
        } else {
            field
                .field("value", &self.value)
                .field("initial_value", &self.initial_value);
        }
        field.finish()
    }
}
