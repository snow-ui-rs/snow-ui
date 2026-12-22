use super::Object;
use crate::Element;
use crate::types::HAlign;
use crate::types::WidgetId;
use masonry::core::{NewWidget, WidgetTag};
use masonry::layout::{Dim, Length};
use masonry::peniko::{ImageAlphaType, ImageData, ImageFormat};
use masonry::properties::Dimensions;
use masonry::properties::types::CrossAxisAlignment;
use masonry::widgets::TextArea;
use masonry::widgets::{
    Button as MasonryButton, Flex, Image, Label, SizedBox, TextInput as MasonryTextInput,
};
fn add_masonry_child(container: Flex, child: &Object, widget: NewWidget<Flex>) -> Flex {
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
#[derive(Default)]
pub(crate) struct Native {
    clicks: Vec<(masonry::core::WidgetId, WidgetId)>,
}

impl crate::mount::Platform for Native {
    type Slot = WidgetTag<Flex>;
    type Label = WidgetTag<Label>;
    type Input = WidgetTag<TextArea<true>>;
}

impl Native {
    pub(crate) fn click_target(&self, source: masonry::core::WidgetId) -> Option<WidgetId> {
        self.clicks
            .iter()
            .find_map(|(widget, id)| (*widget == source).then_some(*id))
    }

    fn button(&mut self, button: &crate::Button) -> NewWidget<MasonryButton> {
        let widget = NewWidget::new(MasonryButton::with_text(button.text.clone()));
        self.clicks.push((widget.id(), button.id));
        widget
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

impl Object {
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
                return NewWidget::new(column)
                    .with_props(crate::Size::dimensions(board.width, board.height));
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
                let label = if text.state.is_some() {
                    let tag = WidgetTag::unique();
                    NewWidget::new(Label::new(region.bind_label(tag, text))).with_tag(tag)
                } else {
                    NewWidget::new(Label::new(text.text.clone()))
                };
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
            Element::Girl(_) => {
                let rgba = image::load_from_memory(include_bytes!("../../assets/girl.png"))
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
                column = column.with_fixed(NewWidget::new(image));
            }

            Element::TextInput(input) => {
                let mut row = Flex::row();
                if !input.label.is_empty() {
                    row = row.with_fixed(NewWidget::new(Label::new(input.label)));
                }
                let tag = WidgetTag::unique();
                let value = region.bind_input(tag, &input.value);
                let area = NewWidget::new(TextArea::new_editable(value)).with_tag(tag);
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
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_clicks_follow_the_source_and_expire_with_the_tree() {
        let mut native = Native::default();
        let first = crate::Button::new("first");
        let second = crate::Button::new("second");
        let a = native.button(&first);
        let b = native.button(&second);
        assert_eq!(native.click_target(b.id()), Some(second.id));
        assert_eq!(native.click_target(a.id()), Some(first.id));
        let unrelated = NewWidget::new(Flex::row());
        assert_eq!(native.click_target(unrelated.id()), None);
        let replacement = Native::default();
        assert_eq!(replacement.click_target(b.id()), None);
    }
}
