use crate::elements::{Element, Text, TextClock};
use crate::layout::{Board, Card, Row};
use crate::traits::IntoObject;
#[cfg(not(target_arch = "wasm32"))]
use crate::types::HAlign;
#[cfg(not(target_arch = "wasm32"))]
use crate::types::WidgetId;
use crate::widgets::Girl;
#[cfg(not(target_arch = "wasm32"))]
use masonry::core::{NewWidget, WidgetTag};
#[cfg(not(target_arch = "wasm32"))]
use masonry::layout::{Dim, Length};
#[cfg(not(target_arch = "wasm32"))]
use masonry::peniko::{ImageAlphaType, ImageData, ImageFormat};
#[cfg(not(target_arch = "wasm32"))]
use masonry::properties::Dimensions;
#[cfg(not(target_arch = "wasm32"))]
use masonry::properties::types::CrossAxisAlignment;
#[cfg(not(target_arch = "wasm32"))]
use masonry::widgets::TextArea;
#[cfg(not(target_arch = "wasm32"))]
use masonry::widgets::{
    Button as MasonryButton, Flex, Image, Label, SizedBox, TextInput as MasonryTextInput,
};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn add_masonry_child(container: Flex, child: &Object, widget: NewWidget<Flex>) -> Flex {
    let h_align = match child {
        Object::Element(Element::Card(card)) => card.h_align,
        Object::Element(Element::Form(form)) => form.h_align,
        Object::Element(Element::Row(row)) => row.h_align,
        _ => return container.with_fixed(widget),
    };
    let alignment = match h_align {
        HAlign::Left => CrossAxisAlignment::Start,
        HAlign::Center => CrossAxisAlignment::Center,
        HAlign::Right => CrossAxisAlignment::End,
    };
    container.with(widget, alignment)
}

#[cfg(not(target_arch = "wasm32"))]
fn sum_tag_counts(
    left: (usize, usize, usize),
    right: (usize, usize, usize),
) -> (usize, usize, usize) {
    (left.0 + right.0, left.1 + right.1, left.2 + right.2)
}

// ── Object enum ──────────────────────────────────────────────────────────────

#[derive(Clone)]
pub enum Object {
    Element(Element),
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub(crate) struct Native {
    pub clicks: Vec<(WidgetTag<MasonryButton>, WidgetId)>,
}

#[cfg(not(target_arch = "wasm32"))]
impl crate::mount::Platform for Native {
    type Slot = WidgetTag<Flex>;
    type Label = WidgetTag<Label>;
    type Input = WidgetTag<TextArea<true>>;
}

#[cfg(not(target_arch = "wasm32"))]
impl Native {
    fn button(&mut self, button: &crate::Button) -> NewWidget<MasonryButton> {
        let tag = WidgetTag::unique();
        self.clicks.push((tag, button.id));
        NewWidget::new(MasonryButton::with_text(button.text)).with_tag(tag)
    }

    pub fn branch(
        child: Option<&Object>,
        region: &mut crate::mount::Region<Self>,
    ) -> NewWidget<Flex> {
        let mut column = Flex::column();
        if let Some(child) = child {
            column = add_masonry_child(column, child, child.mount_native(region));
        }
        NewWidget::new(column)
    }
}

impl std::fmt::Debug for Object {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Element(v) => f.debug_tuple("Element").field(v).finish(),
        }
    }
}

impl Object {
    #[cfg(not(target_arch = "wasm32"))]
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

    #[cfg(not(target_arch = "wasm32"))]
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

    #[cfg(not(target_arch = "wasm32"))]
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

    #[cfg(not(target_arch = "wasm32"))]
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

    #[cfg(not(target_arch = "wasm32"))]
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

    #[cfg(not(target_arch = "wasm32"))]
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

    #[cfg(not(target_arch = "wasm32"))]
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

    #[cfg(not(target_arch = "wasm32"))]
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

    #[cfg(not(target_arch = "wasm32"))]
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

    #[cfg(not(target_arch = "wasm32"))]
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

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn mount_native(
        &self,
        region: &mut crate::mount::Region<Native>,
    ) -> NewWidget<Flex> {
        use crate::mount::Binding;
        let mut column = Flex::column();
        let Object::Element(element) = self;
        match element {
            Element::Board(board) => {
                for child in &board.children {
                    column = add_masonry_child(column, child, child.mount_native(region));
                }
            }
            Element::Card(card) => {
                for child in &card.children {
                    column = add_masonry_child(column, child, child.mount_native(region));
                }
                return NewWidget::new(column).with_props(Dimensions::width(Dim::MaxContent));
            }
            Element::Row(row) => {
                let mut horizontal = Flex::row();
                for child in &row.children {
                    horizontal = horizontal.with_fixed(child.mount_native(region));
                }
                return NewWidget::new(horizontal).with_props(Dimensions::width(Dim::MaxContent));
            }
            Element::Form(form) => {
                for child in &form.children {
                    column = add_masonry_child(column, child, child.mount_native(region));
                }
                let buttons = Flex::row()
                    .main_axis_alignment(masonry::properties::types::MainAxisAlignment::Center)
                    .with_fixed(region.platform.button(&form.submit_button))
                    .with_fixed(region.platform.button(&form.reset_button));
                column = column.with_fixed(
                    NewWidget::new(buttons).with_props(Dimensions::width(Dim::Stretch)),
                );
                return NewWidget::new(column).with_props(Dimensions::width(Dim::MaxContent));
            }
            Element::Switch(switch) => {
                let slot = WidgetTag::unique();
                let contents = region.branch(switch, slot, Native::branch);
                return NewWidget::new(column.with_fixed(contents)).with_tag(slot);
            }
            Element::Text(text) => {
                let value = text.visible_text();
                let mut label = NewWidget::new(Label::new(value.as_str()));
                if text.state.is_some() {
                    let tag = WidgetTag::unique();
                    region.labels.push(Binding::new(tag, text.clone(), value));
                    label = label.with_tag(tag);
                }
                column = column.with_fixed(label);
            }
            Element::Button(button) => column = column.with_fixed(region.platform.button(button)),
            Element::TextClock(clock) => {
                let tag = WidgetTag::unique();
                let value = clock.visible_text();
                column =
                    column.with_fixed(NewWidget::new(Label::new(value.as_str())).with_tag(tag));
                region.clocks.push(Binding::new(tag, clock.clone(), value));
            }
            Element::Girl(_) => return self.into_masonry_widget(),
            Element::TextInput(input) => {
                let mut row = Flex::row();
                if !input.label.is_empty() {
                    row = row.with_fixed(NewWidget::new(Label::new(input.label)));
                }
                let tag = WidgetTag::unique();
                let value = input.value.get();
                let area = NewWidget::new(TextArea::new_editable(&value)).with_tag(tag);
                region
                    .inputs
                    .push(Binding::new(tag, input.value.clone(), value));
                let field = MasonryTextInput::from_text_area(area).with_placeholder(input.name);
                let width = input.name.chars().count() as f64 * 12.0 + 24.0;
                row = row.with_fixed(NewWidget::new(
                    SizedBox::new(NewWidget::new(field)).width(Length::const_px(width)),
                ));
                column = column.with_fixed(NewWidget::new(row));
            }
        }
        NewWidget::new(column)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn into_masonry_widget(&self) -> NewWidget<Flex> {
        match self {
            Object::Element(Element::Board(board)) => board.into_masonry_widget(),
            Object::Element(Element::Card(card)) => card.into_masonry_widget(),
            Object::Element(Element::Row(row)) => row.into_masonry_widget(),
            Object::Element(Element::Girl(_girl)) => {
                let rgba = image::load_from_memory(include_bytes!("../assets/girl.png"))
                    .expect("failed to decode Girl image")
                    .to_rgba8();
                let (width, height) = rgba.dimensions();
                let image_data = ImageData {
                    data: rgba.into_raw().into(),
                    format: ImageFormat::Rgba8,
                    alpha_type: ImageAlphaType::Alpha,
                    width,
                    height,
                };
                let image = NewWidget::new(Image::new(image_data).with_alt_text("Girl"));
                let image =
                    SizedBox::new(image).size(Length::const_px(300.0), Length::const_px(450.0));
                let mut column = Flex::column();
                column = column.with_fixed(NewWidget::new(image));
                NewWidget::new(column)
            }
            Object::Element(Element::Text(text)) => text.into_masonry_widget(),
            Object::Element(Element::TextClock(text_clock)) => {
                let mut column = Flex::column();
                column = column.with_fixed(NewWidget::new(Label::new(
                    text_clock.visible_text().as_str(),
                )));
                NewWidget::new(column)
            }
            Object::Element(Element::Button(button)) => button.into_masonry_widget(),
            Object::Element(Element::Form(form)) => form.clone().into_masonry_widget(),
            Object::Element(Element::TextInput(text_input)) => text_input.into_masonry_widget(),
            Object::Element(Element::Switch(switch_)) => switch_.into_masonry_widget(),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn text_clock_count(&self) -> usize {
        match self {
            Object::Element(Element::TextClock(_)) => 1,
            Object::Element(Element::Board(board)) => {
                board.children.iter().map(Object::text_clock_count).sum()
            }
            Object::Element(Element::Card(card)) => {
                card.children.iter().map(Object::text_clock_count).sum()
            }
            Object::Element(Element::Row(row)) => {
                row.children.iter().map(Object::text_clock_count).sum()
            }
            Object::Element(Element::Form(form)) => {
                form.children.iter().map(Object::text_clock_count).sum()
            }
            Object::Element(Element::Switch(switch_)) => switch_
                .children
                .get(
                    switch_
                        .active_index()
                        .min(switch_.children.len().saturating_sub(1)),
                )
                .map_or(0, Object::text_clock_count),
            Object::Element(
                Element::Text(_) | Element::Button(_) | Element::TextInput(_) | Element::Girl(_),
            ) => 0,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn text_clock_values(&self, values: &mut Vec<String>) {
        match self {
            Object::Element(Element::TextClock(clock)) => values.push(clock.visible_text()),
            Object::Element(Element::Board(board)) => {
                for child in &board.children {
                    child.text_clock_values(values);
                }
            }
            Object::Element(Element::Card(card)) => {
                for child in &card.children {
                    child.text_clock_values(values);
                }
            }
            Object::Element(Element::Row(row)) => {
                for child in &row.children {
                    child.text_clock_values(values);
                }
            }
            Object::Element(Element::Form(form)) => {
                for child in &form.children {
                    child.text_clock_values(values);
                }
            }
            Object::Element(Element::Switch(switch_)) => {
                if let Some(child) = switch_.children.get(
                    switch_
                        .active_index()
                        .min(switch_.children.len().saturating_sub(1)),
                ) {
                    child.text_clock_values(values);
                }
            }
            Object::Element(
                Element::Text(_) | Element::Button(_) | Element::TextInput(_) | Element::Girl(_),
            ) => {}
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn into_masonry_widget_with_clock_tags(
        &self,
        tags: &[WidgetTag<Label>],
        next_tag: &mut usize,
    ) -> NewWidget<Flex> {
        let mut column = Flex::column();
        match self {
            Object::Element(Element::Board(board)) => {
                for child in &board.children {
                    let widget = child.into_masonry_widget_with_clock_tags(tags, next_tag);
                    column = add_masonry_child(column, child, widget);
                }
            }
            Object::Element(Element::Card(card)) => {
                for child in &card.children {
                    let widget = child.into_masonry_widget_with_clock_tags(tags, next_tag);
                    column = add_masonry_child(column, child, widget);
                }
                return NewWidget::new(column).with_props(Dimensions::width(Dim::MaxContent));
            }
            Object::Element(Element::Row(row)) => {
                let mut horizontal = Flex::row();
                for child in &row.children {
                    horizontal = horizontal
                        .with_fixed(child.into_masonry_widget_with_clock_tags(tags, next_tag));
                }
                return NewWidget::new(horizontal).with_props(Dimensions::width(Dim::MaxContent));
            }
            Object::Element(Element::Form(form)) => {
                for child in &form.children {
                    let widget = child.into_masonry_widget_with_clock_tags(tags, next_tag);
                    column = add_masonry_child(column, child, widget);
                }
                return NewWidget::new(column).with_props(Dimensions::width(Dim::MaxContent));
            }
            Object::Element(Element::Switch(switch_)) => {
                if let Some(child) = switch_.children.get(
                    switch_
                        .active_index()
                        .min(switch_.children.len().saturating_sub(1)),
                ) {
                    let widget = child.into_masonry_widget_with_clock_tags(tags, next_tag);
                    column = add_masonry_child(column, child, widget);
                }
            }
            Object::Element(Element::TextClock(clock)) => {
                let tag = tags[*next_tag];
                *next_tag += 1;
                let label = NewWidget::new(Label::new(clock.visible_text().as_str())).with_tag(tag);
                column = column.with_fixed(label);
            }
            Object::Element(Element::Girl(_)) => {
                return self.into_masonry_widget();
            }
            Object::Element(Element::Text(text)) => return text.into_masonry_widget(),
            Object::Element(Element::Button(button)) => return button.into_masonry_widget(),
            Object::Element(Element::TextInput(input)) => return input.into_masonry_widget(),
        }
        NewWidget::new(column)
    }

    pub fn update_text_recursive(&mut self, text: impl Into<String>) {
        self.apply_update(&crate::SnowUpdate::SetText {
            id: 0,
            text: text.into(),
        });
    }

    pub fn update_button_text_recursive(&mut self, text: impl Into<String>) {
        self.apply_update(&crate::SnowUpdate::SetButtonText {
            id: 0,
            text: text.into(),
        });
    }

    /// Nonzero IDs address individual controls, including inactive branches.
    /// Zero retains the original recursive update behavior.
    pub fn apply_update(&mut self, update: &crate::SnowUpdate) {
        use crate::SnowUpdate::{SetButtonText, SetText};
        let Object::Element(element) = self;
        let children = match element {
            Element::Board(board) => &mut board.children,
            Element::Card(card) => &mut card.children,
            Element::Row(row) => &mut row.children,
            Element::Switch(switch) => &mut switch.children,
            Element::Form(form) => {
                if let SetButtonText { id, text } = update {
                    for button in [&mut form.submit_button, &mut form.reset_button] {
                        if *id == button.id.update_id() {
                            button.set_text(text);
                        }
                    }
                }
                &mut form.children
            }
            Element::Text(label) => {
                if let SetText { id, text } = update
                    && (*id == 0 || *id == label.id.update_id())
                {
                    label.set_text(text);
                }
                return;
            }
            Element::Button(button) => {
                if let SetButtonText { id, text } = update
                    && (*id == 0 || *id == button.id.update_id())
                {
                    button.set_text(text);
                }
                return;
            }
            _ => return,
        };
        for child in children {
            child.apply_update(update);
        }
    }

    pub fn apply_message(&mut self, message: &crate::backend::SnowMessage) {
        for update in message.to_updates() {
            self.apply_update(&update);
        }
    }
}

// ── From impls ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct World {
    pub root: Object,
    pub data: crate::data::Data,
}

impl Object {
    fn collect_button_ids(&self, ids: &mut Vec<u64>) {
        let Object::Element(element) = self;
        let children = match element {
            Element::Button(button) => return ids.push(button.id.update_id()),
            Element::Board(board) => &board.children,
            Element::Card(card) => &card.children,
            Element::Row(row) => &row.children,
            Element::Form(form) => {
                for child in &form.children {
                    child.collect_button_ids(ids);
                }
                ids.extend([
                    form.submit_button.id.update_id(),
                    form.reset_button.id.update_id(),
                ]);
                return;
            }
            Element::Switch(switch) => {
                if let Some(child) = switch.children.get(switch.active_index()) {
                    child.collect_button_ids(ids);
                }
                return;
            }
            _ => return,
        };
        for child in children {
            child.collect_button_ids(ids);
        }
    }

    pub fn has_text_clock(&self) -> bool {
        match self {
            Object::Element(Element::TextClock(_)) => true,
            Object::Element(Element::Board(board)) => {
                board.children.iter().any(Object::has_text_clock)
            }
            Object::Element(Element::Card(card)) => {
                card.children.iter().any(Object::has_text_clock)
            }
            Object::Element(Element::Row(row)) => row.children.iter().any(Object::has_text_clock),
            Object::Element(Element::Form(form)) => {
                form.children.iter().any(Object::has_text_clock)
            }
            Object::Element(Element::Switch(switch_)) => {
                switch_.children.iter().any(Object::has_text_clock)
            }
            Object::Element(
                Element::Text(_) | Element::Button(_) | Element::TextInput(_) | Element::Girl(_),
            ) => false,
        }
    }

    pub fn switch_active_indices(&self, indices: &mut Vec<usize>) {
        match self {
            Object::Element(Element::Switch(switch_)) => {
                indices.push(switch_.active_index());
                for child in &switch_.children {
                    child.switch_active_indices(indices);
                }
            }
            Object::Element(Element::Board(board)) => {
                for child in &board.children {
                    child.switch_active_indices(indices);
                }
            }
            Object::Element(Element::Card(card)) => {
                for child in &card.children {
                    child.switch_active_indices(indices);
                }
            }
            Object::Element(Element::Row(row)) => {
                for child in &row.children {
                    child.switch_active_indices(indices);
                }
            }
            Object::Element(Element::Form(form)) => {
                for child in &form.children {
                    child.switch_active_indices(indices);
                }
            }
            Object::Element(
                Element::Text(_)
                | Element::TextClock(_)
                | Element::Button(_)
                | Element::TextInput(_)
                | Element::Girl(_),
            ) => {}
        }
    }
}

impl World {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn into_masonry_widget(&self) -> NewWidget<Flex> {
        self.root.into_masonry_widget()
    }

    pub fn button_ids(&self) -> Vec<u64> {
        let mut ids = Vec::new();
        self.root.collect_button_ids(&mut ids);
        ids
    }

    pub fn apply_update(&mut self, update: &crate::backend::SnowUpdate) {
        self.root.apply_update(update);
    }

    pub fn apply_message(&mut self, message: &crate::backend::SnowMessage) {
        self.root.apply_message(message);
    }
}

impl Default for World {
    fn default() -> Self {
        Self {
            root: Object::from(Element::from(Board::default())),
            data: crate::data::Data::default(),
        }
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
        // Convert number to a textual representation for demonstration.
        let s = format!("{}", n);
        let leaked: &'static str = Box::leak(s.into_boxed_str());
        Text {
            text: leaked,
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

#[cfg(not(target_arch = "wasm32"))]
impl crate::mount::Render<Native> for masonry::app::RenderRoot {
    fn replace(
        &mut self,
        slot: &WidgetTag<Flex>,
        child: Option<&Object>,
        region: &mut crate::mount::Region<Native>,
    ) {
        use masonry::core::CollectionWidget;
        let contents = Native::branch(child, region);
        self.edit_widget_with_tag(*slot, |mut container| {
            Flex::remove(&mut container, 0);
            Flex::add_fixed(&mut container, contents);
        });
    }

    fn label(&mut self, tag: &WidgetTag<Label>, value: &str) {
        self.edit_widget_with_tag(*tag, |mut label| {
            Label::set_text(&mut label, value.to_owned());
        });
    }

    fn input(&mut self, tag: &WidgetTag<TextArea<true>>, value: &str) {
        self.edit_widget_with_tag(*tag, |mut area| {
            TextArea::reset_text(&mut area, value);
        });
    }
}
