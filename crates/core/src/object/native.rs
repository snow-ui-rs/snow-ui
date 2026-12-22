use super::{Object, password::Password};
use crate::Element;
use crate::mount::Click;
use crate::types::HAlign;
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
    clicks: Vec<(masonry::core::WidgetId, Click)>,
}

#[derive(Clone, Copy)]
pub(crate) enum Field {
    Plain(WidgetTag<TextArea<true>>, u32),
    Password(WidgetTag<Password>),
}

impl crate::mount::Platform for Native {
    type Slot = WidgetTag<Flex>;
    type Label = WidgetTag<Label>;
    type Input = Field;
}

impl Native {
    pub(crate) fn click_target(&self, source: masonry::core::WidgetId) -> Option<Click> {
        self.clicks
            .iter()
            .find_map(|(widget, id)| (*widget == source).then(|| id.clone()))
    }

    fn button(&mut self, button: &crate::Button, action: Click) -> NewWidget<MasonryButton> {
        let widget = NewWidget::new(MasonryButton::with_text(button.text.clone()));
        self.clicks.push((widget.id(), action));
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
                let (submit, reset) = Click::form(form);
                let buttons = Flex::row()
                    .main_axis_alignment(masonry::properties::types::MainAxisAlignment::Center)
                    .with_fixed(region.platform.button(&form.submit_button, submit))
                    .with_fixed(region.platform.button(&form.reset_button, reset));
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
            Element::Button(button) => {
                column = column.with_fixed(region.platform.button(button, Click::Button(button.id)))
            }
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
                if input.is_password() {
                    let tag = WidgetTag::unique();
                    region.bind_input(Field::Password(tag), &input.value);
                    let field = Password::new(input.value.clone(), input.max_len);
                    row = row.with_fixed(NewWidget::new(field).with_tag(tag));
                } else {
                    let tag = WidgetTag::unique();
                    let value = region.bind_input(Field::Plain(tag, input.max_len), &input.value);
                    let area = NewWidget::new(TextArea::new_editable(value)).with_tag(tag);
                    let field = MasonryTextInput::from_text_area(area).with_placeholder(input.name);
                    let width = input.name.chars().count() as f64 * 12.0 + 24.0;
                    row = row.with_fixed(NewWidget::new(
                        SizedBox::new(NewWidget::new(field)).width(Length::const_px(width)),
                    ));
                }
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

    fn input(&mut self, field: &Field, value: &str) {
        match *field {
            Field::Plain(tag, _) => self.edit_widget_with_tag(tag, |mut area| {
                TextArea::reset_text(&mut area, value);
            }),
            Field::Password(tag) => self.edit_widget_with_tag(tag, |mut area| {
                area.widget.sync(value);
                area.ctx.request_render();
            }),
        }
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
        let a = native.button(&first, Click::Button(first.id));
        let b = native.button(&second, Click::Button(second.id));
        assert!(matches!(native.click_target(b.id()),Some(Click::Button(id)) if id == second.id));
        assert!(matches!(native.click_target(a.id()),Some(Click::Button(id)) if id == first.id));
        let unrelated = NewWidget::new(Flex::row());
        assert!(native.click_target(unrelated.id()).is_none());
        let replacement = Native::default();
        assert!(replacement.click_target(b.id()).is_none());
    }
}

#[cfg(test)]
mod field_tests {
    use super::*;
    use crate::{Form, TextInput, World, mount::Region};
    use masonry::app::{RenderRoot, RenderRootOptions};
    use masonry::core::WindowEvent;
    use masonry::core::{
        Ime, TextEvent,
        keyboard::{Key, NamedKey},
    };
    use std::sync::{Arc, mpsc};

    #[test]
    fn password_edits_are_masked_in_the_native_render_tree() {
        let field = TextInput {
            r#type: "password",
            max_len: 4,
            ..Default::default()
        }
        .with_value("a");
        let mut region = Region::default();
        let mut renderer = RenderRoot::new(
            Object::from(field.clone()).mount_native(&mut region),
            |_| {},
            RenderRootOptions {
                default_properties: masonry::theme::default_property_set().into(),
                use_system_fonts: false,
                size_policy: Default::default(),
                size: (640, 480).into(),
                scale_factor: 1.0,
                test_font: None,
            },
        );
        let Field::Password(tag) = region.inputs[0].handle else {
            panic!("ordinary editor")
        };
        let id = renderer.get_widget_with_tag(tag).unwrap().id();
        renderer.focus_on(Some(id));
        renderer.handle_text_event(TextEvent::preedit("ignored".into()));
        assert_eq!(field.value.get(), "a");
        renderer.handle_text_event(TextEvent::Ime(Ime::Commit("雪".into())));
        renderer.handle_text_event(TextEvent::ClipboardPaste("😀x".into()));
        assert_eq!(field.value.get(), "a雪😀");
        renderer.handle_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowLeft)));
        renderer.handle_text_event(TextEvent::key_down(Key::Named(NamedKey::Backspace)));
        renderer.handle_text_event(TextEvent::key_down(Key::Character("z".into())));
        assert_eq!(field.value.get(), "az😀");
        region.refresh(&mut renderer);
        renderer.handle_window_event(WindowEvent::EnableAccessTree);
        let (_, tree) = renderer.redraw();
        let tree = tree.unwrap();
        let node = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == masonry::accesskit::Role::PasswordInput)
            .unwrap();
        assert_eq!(node.1.value(), Some("•••"));
        assert!(!format!("{tree:?}").contains("az😀"));
        field.value.set(String::new());
        region.refresh(&mut renderer);
        renderer.handle_text_event(TextEvent::ClipboardPaste("12345".into()));
        assert_eq!(field.value.get(), "1234");
    }

    #[test]
    fn mounted_form_actions_follow_the_reconciled_state_and_release_on_drop() {
        let (tx, rx) = mpsc::channel();
        let original = TextInput::default().with_value("original");
        let mut world = World::new(Form {
            children: vec![original.clone().into()],
            ..Default::default()
        });
        original.value.set("edited".into());
        let replacement = TextInput {
            id: original.id,
            ..Default::default()
        }
        .with_value("default");
        let token = Arc::new(());
        let weak = Arc::downgrade(&token);
        world.reconcile(Form {
            children: vec![replacement.into()],
            submit_handler: Arc::new(move |form: &Form| {
                let _ = &token;
                tx.send(form.values()).unwrap();
                async {}
            }),
            ..Default::default()
        });
        let mut region = Region::default();
        let _root = world.root.mount_native(&mut region);
        drop(world);
        let [(_, submit), (_, reset)] = region.platform.clicks.as_slice() else {
            unreachable!()
        };
        submit.dispatch();
        reset.dispatch();
        assert_eq!(
            rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap()[0].1,
            "edited"
        );
        assert_eq!(original.value.get(), "default");
        drop(region);
        assert!(rx.recv_timeout(std::time::Duration::from_secs(3)).is_err());
        assert!(weak.upgrade().is_none());
    }
}
