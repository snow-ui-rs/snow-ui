use crate::state::State;
use crate::types::WidgetId;

#[derive(Clone)]
pub struct Text {
    pub id: WidgetId,
    pub text: std::sync::Arc<str>,
    pub state: Option<std::sync::Arc<dyn Fn() -> String + Send + Sync + 'static>>,
}

impl Default for Text {
    fn default() -> Self {
        Self {
            id: WidgetId::new(),
            text: Default::default(),
            state: None,
        }
    }
}

impl std::fmt::Debug for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Text")
            .field("id", &self.id)
            .field("text", &self.text)
            .field("state", &self.state.as_ref().map(|_| "<bound>"))
            .finish()
    }
}

impl Text {
    pub fn from_state<T>(state: &State<T>) -> Self
    where
        T: Clone + std::fmt::Display + Send + Sync + 'static,
    {
        let live_state = state.clone();
        Self {
            id: WidgetId::new(),
            text: Default::default(),
            state: Some(std::sync::Arc::new(move || live_state.get().to_string())),
        }
    }

    pub fn visible_text(&self) -> String {
        self.state
            .as_ref()
            .map(|value| value())
            .unwrap_or_else(|| self.text.to_string())
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into().into();
        self.state = None;
    }
}

impl crate::traits::IntoObject for Text {
    fn into_object(self) -> crate::Object {
        crate::Object::Text(self)
    }
}

#[cfg(test)]
mod tests {
    use super::Text;
    use crate::state::State;

    #[test]
    fn text_uses_bound_state_as_visible_text() {
        let state = State::new(1u128);
        let text = Text::from_state(&state);

        assert_eq!(text.visible_text(), "1");
        state.set(2);
        assert_eq!(text.visible_text(), "2");
    }

    #[test]
    fn text_without_state_uses_static_text() {
        let text = Text {
            text: "hello".into(),
            ..Text::default()
        };

        assert_eq!(text.visible_text(), "hello");
    }
}
