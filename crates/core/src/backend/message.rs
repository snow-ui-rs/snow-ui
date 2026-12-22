use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnowAction {
    ButtonClicked { button_id: u64, count: usize },
    SetText { id: u64, text: String },
    SetButtonText { id: u64, text: String },
}

impl SnowAction {
    pub fn to_update(&self) -> SnowUpdate {
        match self {
            SnowAction::ButtonClicked { button_id, count } => SnowUpdate::SetButtonText {
                id: *button_id,
                text: format!("Clicked {count} times"),
            },
            SnowAction::SetText { id, text } => SnowUpdate::SetText {
                id: *id,
                text: text.clone(),
            },
            SnowAction::SetButtonText { id, text } => SnowUpdate::SetButtonText {
                id: *id,
                text: text.clone(),
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnowMessage {
    ButtonClicked { button_id: u64, count: usize },
}

impl SnowMessage {
    pub fn to_updates(&self) -> Vec<SnowUpdate> {
        match self {
            SnowMessage::ButtonClicked { button_id, count } => vec![
                SnowUpdate::SetButtonText {
                    id: *button_id,
                    text: format!("Clicked {count} times"),
                },
                SnowUpdate::SetText {
                    id: 1,
                    text: format!("Snow UI + Masonry ({count})"),
                },
            ],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnowUpdate {
    SetText { id: u64, text: String },
    SetButtonText { id: u64, text: String },
}

#[derive(Clone, Debug, Default)]
pub struct SnowState {
    pub values: HashMap<u64, String>,
}

impl SnowState {
    pub fn set(&mut self, id: u64, value: impl Into<String>) {
        // Broadcasts are resolved against a typed tree, never a shared map slot.
        if id != 0 {
            self.values.insert(id, value.into());
        }
    }

    pub fn get(&self, id: u64, fallback: &str) -> String {
        if id == 0 {
            return fallback.to_owned();
        }
        self.values
            .get(&id)
            .cloned()
            .unwrap_or_else(|| fallback.to_string())
    }

    pub fn apply_update(&mut self, update: &SnowUpdate) {
        match update {
            SnowUpdate::SetText { id, text } | SnowUpdate::SetButtonText { id, text } => {
                self.set(*id, text.clone());
            }
        }
    }

    pub fn apply_message(&mut self, message: &SnowMessage) {
        for update in message.to_updates() {
            self.apply_update(&update);
        }
    }
}
