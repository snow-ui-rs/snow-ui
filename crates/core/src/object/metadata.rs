//! Queries for the native tag and form traversal order.
use super::Object;
use crate::{Element, WidgetId};

fn sum_tag_counts(
    left: (usize, usize, usize),
    right: (usize, usize, usize),
) -> (usize, usize, usize) {
    (left.0 + right.0, left.1 + right.1, left.2 + right.2)
}

impl Object {
    pub fn native_tag_counts(&self) -> (usize, usize, usize) {
        match self {
            Object::Element(Element::Text(_)) => (1, 0, 0),
            Object::Element(Element::Button(_)) => (0, 1, 0),
            Object::Element(Element::TextClock(_)) => (0, 0, 1),
            Object::Element(Element::Board(board)) => board
                .children
                .iter()
                .map(Object::native_tag_counts)
                .fold((0, 0, 0), sum_tag_counts),
            Object::Element(Element::Card(card)) => card
                .children
                .iter()
                .map(Object::native_tag_counts)
                .fold((0, 0, 0), sum_tag_counts),
            Object::Element(Element::Row(row)) => row
                .children
                .iter()
                .map(Object::native_tag_counts)
                .fold((0, 0, 0), sum_tag_counts),
            Object::Element(Element::Form(form)) => {
                let children = form
                    .children
                    .iter()
                    .map(Object::native_tag_counts)
                    .fold((0, 0, 0), sum_tag_counts);
                (children.0, children.1 + 2, children.2)
            }
            Object::Element(Element::Switch(switch_)) => switch_
                .children
                .get(
                    switch_
                        .active_index()
                        .min(switch_.children.len().saturating_sub(1)),
                )
                .map_or((0, 0, 0), Object::native_tag_counts),
            Object::Element(Element::TextInput(input)) => {
                (usize::from(!input.label.is_empty()), 0, 0)
            }
            Object::Element(Element::Girl(_)) => (0, 0, 0),
        }
    }

    pub fn native_interactive_count(&self) -> usize {
        match self {
            Object::Element(Element::Button(_)) => 1,
            Object::Element(Element::Form(form)) => {
                1 + form
                    .children
                    .iter()
                    .map(Object::native_interactive_count)
                    .sum::<usize>()
            }
            Object::Element(Element::Board(board)) => board
                .children
                .iter()
                .map(Object::native_interactive_count)
                .sum(),
            Object::Element(Element::Card(card)) => card
                .children
                .iter()
                .map(Object::native_interactive_count)
                .sum(),
            Object::Element(Element::Row(row)) => row
                .children
                .iter()
                .map(Object::native_interactive_count)
                .sum(),
            Object::Element(Element::Switch(switch_)) => switch_
                .children
                .get(
                    switch_
                        .active_index()
                        .min(switch_.children.len().saturating_sub(1)),
                )
                .map_or(0, Object::native_interactive_count),
            _ => 0,
        }
    }

    pub fn native_input_count(&self) -> usize {
        match self {
            Object::Element(Element::TextInput(_)) => 1,
            Object::Element(Element::Form(form)) => {
                form.children.iter().map(Object::native_input_count).sum()
            }
            Object::Element(Element::Board(board)) => {
                board.children.iter().map(Object::native_input_count).sum()
            }
            Object::Element(Element::Card(card)) => {
                card.children.iter().map(Object::native_input_count).sum()
            }
            Object::Element(Element::Row(row)) => {
                row.children.iter().map(Object::native_input_count).sum()
            }
            Object::Element(Element::Switch(switch_)) => switch_
                .children
                .get(
                    switch_
                        .active_index()
                        .min(switch_.children.len().saturating_sub(1)),
                )
                .map_or(0, Object::native_input_count),
            _ => 0,
        }
    }

    pub fn native_input_states(&self, states: &mut Vec<crate::state::State<String>>) {
        match self {
            Object::Element(Element::TextInput(input)) => states.push(input.value.clone()),
            Object::Element(Element::Form(form)) => {
                for child in &form.children {
                    child.native_input_states(states);
                }
            }
            Object::Element(Element::Board(board)) => {
                for child in &board.children {
                    child.native_input_states(states);
                }
            }
            Object::Element(Element::Card(card)) => {
                for child in &card.children {
                    child.native_input_states(states);
                }
            }
            Object::Element(Element::Row(row)) => {
                for child in &row.children {
                    child.native_input_states(states);
                }
            }
            Object::Element(Element::Switch(switch_)) => {
                if let Some(child) = switch_.children.get(
                    switch_
                        .active_index()
                        .min(switch_.children.len().saturating_sub(1)),
                ) {
                    child.native_input_states(states);
                }
            }
            _ => {}
        }
    }

    pub fn native_interactive_ids(&self, ids: &mut Vec<WidgetId>) {
        match self {
            Object::Element(Element::Button(button)) => ids.push(button.id),
            Object::Element(Element::Form(form)) => {
                for child in &form.children {
                    child.native_interactive_ids(ids);
                }
                ids.push(form.submit_button.id);
            }
            Object::Element(Element::Board(board)) => {
                for child in &board.children {
                    child.native_interactive_ids(ids);
                }
            }
            Object::Element(Element::Card(card)) => {
                for child in &card.children {
                    child.native_interactive_ids(ids);
                }
            }
            Object::Element(Element::Row(row)) => {
                for child in &row.children {
                    child.native_interactive_ids(ids);
                }
            }
            Object::Element(Element::Switch(switch_)) => {
                if let Some(child) = switch_.children.get(
                    switch_
                        .active_index()
                        .min(switch_.children.len().saturating_sub(1)),
                ) {
                    child.native_interactive_ids(ids);
                }
            }
            _ => {}
        }
    }

    pub fn native_reset_count(&self) -> usize {
        match self {
            Object::Element(Element::Form(form)) => {
                1 + form
                    .children
                    .iter()
                    .map(Object::native_reset_count)
                    .sum::<usize>()
            }
            Object::Element(Element::Board(board)) => {
                board.children.iter().map(Object::native_reset_count).sum()
            }
            Object::Element(Element::Card(card)) => {
                card.children.iter().map(Object::native_reset_count).sum()
            }
            Object::Element(Element::Row(row)) => {
                row.children.iter().map(Object::native_reset_count).sum()
            }
            Object::Element(Element::Switch(switch_)) => switch_
                .children
                .get(
                    switch_
                        .active_index()
                        .min(switch_.children.len().saturating_sub(1)),
                )
                .map_or(0, Object::native_reset_count),
            _ => 0,
        }
    }

    pub fn native_form_count(&self) -> usize {
        match self {
            Object::Element(Element::Form(form)) => {
                1 + form
                    .children
                    .iter()
                    .map(Object::native_form_count)
                    .sum::<usize>()
            }
            Object::Element(Element::Board(board)) => {
                board.children.iter().map(Object::native_form_count).sum()
            }
            Object::Element(Element::Card(card)) => {
                card.children.iter().map(Object::native_form_count).sum()
            }
            Object::Element(Element::Row(row)) => {
                row.children.iter().map(Object::native_form_count).sum()
            }
            Object::Element(Element::Switch(switch_)) => switch_
                .children
                .get(
                    switch_
                        .active_index()
                        .min(switch_.children.len().saturating_sub(1)),
                )
                .map_or(0, Object::native_form_count),
            _ => 0,
        }
    }

    pub fn native_form_at_reset_index(&self, target: &mut usize) -> Option<Object> {
        match self {
            Object::Element(Element::Form(form)) => {
                for child in &form.children {
                    if let Some(found) = child.native_form_at_reset_index(target) {
                        return Some(found);
                    }
                }
                if *target == 0 {
                    Some(self.clone())
                } else {
                    *target -= 1;
                    None
                }
            }
            Object::Element(Element::Board(board)) => board
                .children
                .iter()
                .find_map(|child| child.native_form_at_reset_index(target)),
            Object::Element(Element::Card(card)) => card
                .children
                .iter()
                .find_map(|child| child.native_form_at_reset_index(target)),
            Object::Element(Element::Row(row)) => row
                .children
                .iter()
                .find_map(|child| child.native_form_at_reset_index(target)),
            Object::Element(Element::Switch(switch_)) => switch_
                .children
                .get(
                    switch_
                        .active_index()
                        .min(switch_.children.len().saturating_sub(1)),
                )
                .and_then(|child| child.native_form_at_reset_index(target)),
            _ => None,
        }
    }

    pub fn native_form_tag_offsets(
        &self,
        target: &mut usize,
        text: &mut usize,
        button: &mut usize,
        click: &mut usize,
        input: &mut usize,
        clock: &mut usize,
        reset: &mut usize,
    ) -> Option<(usize, usize, usize, usize, usize, usize)> {
        match self {
            Object::Element(Element::Form(form)) => {
                let starts = (*text, *button, *click, *input, *clock, *reset);
                for child in &form.children {
                    if let Some(found) = child
                        .native_form_tag_offsets(target, text, button, click, input, clock, reset)
                    {
                        return Some(found);
                    }
                }
                if *target == 0 {
                    Some(starts)
                } else {
                    *target -= 1;
                    *button += 2;
                    *click += 1;
                    *reset += 1;
                    None
                }
            }
            Object::Element(Element::Board(board)) => board.children.iter().find_map(|child| {
                child.native_form_tag_offsets(target, text, button, click, input, clock, reset)
            }),
            Object::Element(Element::Card(card)) => card.children.iter().find_map(|child| {
                child.native_form_tag_offsets(target, text, button, click, input, clock, reset)
            }),
            Object::Element(Element::Row(row)) => row.children.iter().find_map(|child| {
                child.native_form_tag_offsets(target, text, button, click, input, clock, reset)
            }),
            Object::Element(Element::Switch(switch_)) => switch_
                .children
                .get(
                    switch_
                        .active_index()
                        .min(switch_.children.len().saturating_sub(1)),
                )
                .and_then(|child| {
                    child.native_form_tag_offsets(target, text, button, click, input, clock, reset)
                }),
            _ => {
                let (text_count, button_count, clock_count) = self.native_tag_counts();
                *text += text_count;
                *button += button_count;
                *click += self.native_interactive_count();
                *input += self.native_input_count();
                *clock += clock_count;
                *reset += self.native_reset_count();
                None
            }
        }
    }

    pub fn native_text_values(
        &self,
        text_values: &mut Vec<String>,
        button_values: &mut Vec<String>,
        clock_values: &mut Vec<String>,
    ) {
        match self {
            Object::Element(Element::Text(text)) => text_values.push(text.visible_text()),
            Object::Element(Element::Button(button)) => button_values.push(button.text.to_string()),
            Object::Element(Element::TextClock(clock)) => clock_values.push(clock.visible_text()),
            Object::Element(Element::Board(board)) => {
                for child in &board.children {
                    child.native_text_values(text_values, button_values, clock_values);
                }
            }
            Object::Element(Element::Card(card)) => {
                for child in &card.children {
                    child.native_text_values(text_values, button_values, clock_values);
                }
            }
            Object::Element(Element::Row(row)) => {
                for child in &row.children {
                    child.native_text_values(text_values, button_values, clock_values);
                }
            }
            Object::Element(Element::Form(form)) => {
                for child in &form.children {
                    child.native_text_values(text_values, button_values, clock_values);
                }
                button_values.push(form.submit_button.text.to_string());
                button_values.push(form.reset_button.text.to_string());
            }
            Object::Element(Element::Switch(switch_)) => {
                if let Some(child) = switch_.children.get(
                    switch_
                        .active_index()
                        .min(switch_.children.len().saturating_sub(1)),
                ) {
                    child.native_text_values(text_values, button_values, clock_values);
                }
            }
            Object::Element(Element::TextInput(input)) => {
                if !input.label.is_empty() {
                    text_values.push(input.label.to_string());
                }
            }
            Object::Element(Element::Girl(_)) => {}
        }
    }
}
