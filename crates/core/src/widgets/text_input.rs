use crate::types::WidgetId;

/// HTML input kind. Desktop masks passwords and edits other kinds as text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputType {
    #[default]
    Text,
    Password,
    Email,
    Number,
    Search,
    Url,
}

impl InputType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Password => "password",
            Self::Email => "email",
            Self::Number => "number",
            Self::Search => "search",
            Self::Url => "url",
        }
    }
}

#[derive(Clone)]
pub struct TextInput {
    pub id: WidgetId,
    pub label: &'static str,
    pub name: &'static str,
    pub input_type: InputType,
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
            input_type: InputType::Text,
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

impl crate::traits::IntoObject for TextInput {
    fn into_object(self) -> crate::Object {
        crate::Object::TextInput(self)
    }
}

impl TextInput {
    pub(crate) fn is_password(&self) -> bool {
        self.input_type == InputType::Password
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
            .field("input_type", &self.input_type)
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
