//! Native password entry. Paint and accessibility output only use the character
//! count. Copy and cut never export the password to the clipboard.
use crate::State;
use crate::widgets::text_input::limited;
use masonry::accesskit::{Node, Role};
use masonry::core::keyboard::{Key, KeyState, NamedKey};
use masonry::core::{
    AccessCtx, ChildrenIds, EventCtx, Ime, LayoutCtx, MeasureCtx, PaintCtx, PointerEvent,
    PropertiesMut, PropertiesRef, RegisterCtx, TextEvent, Update, UpdateCtx, Widget,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Circle, Rect, Size};
use masonry::layout::{LenReq, Length};
use masonry::peniko::Color;

const STEP: f64 = 10.;
const PAD: f64 = 6.;

pub(crate) struct Password {
    value: State<String>,
    limit: u32,
    // Offsets are Unicode scalar indices, independent of UTF-8 byte length.
    cursor: usize,
    anchor: usize,
    offset: usize,
    size: Size,
}

impl Password {
    pub fn new(value: State<String>, limit: u32) -> Self {
        let cursor = value.borrow().chars().count();
        Self {
            value,
            limit,
            cursor,
            anchor: cursor,
            offset: 0,
            size: Size::ZERO,
        }
    }

    fn move_to(&mut self, index: usize, extend: bool) {
        self.cursor = index;
        if !extend {
            self.anchor = index;
        }
        self.scroll();
    }

    fn capacity(&self) -> usize {
        ((self.size.width - 2. * PAD) / STEP).floor().max(1.) as usize
    }

    fn scroll(&mut self) {
        self.offset = self
            .offset
            .clamp(self.cursor.saturating_sub(self.capacity()), self.cursor);
    }

    pub fn sync(&mut self, text: &str) {
        let len = text.chars().count();
        self.anchor = self.anchor.min(len);
        self.move_to(self.cursor.min(len), true);
    }

    fn replace(&mut self, inserted: &str) {
        let mut value = self.value.get();
        let start = self.cursor.min(self.anchor);
        let end = self.cursor.max(self.anchor);
        let byte = |index| {
            value
                .char_indices()
                .nth(index)
                .map_or(value.len(), |(i, _)| i)
        };
        let range = byte(start)..byte(end);
        let clean: String = inserted.chars().filter(|ch| !ch.is_control()).collect();
        let replacement = if self.limit == 0 {
            clean.as_str()
        } else {
            let used = value[..range.start].encode_utf16().count()
                + value[range.end..].encode_utf16().count();
            let room = self.limit.saturating_sub(used as u32);
            if room == 0 { "" } else { limited(&clean, room) }
        };
        if !inserted.is_empty() && replacement.is_empty() {
            return;
        }
        value.replace_range(range, replacement);
        self.move_to(start + replacement.chars().count(), false);
        self.value.set(value);
    }

    fn edit(&mut self, event: &TextEvent) -> bool {
        match event {
            TextEvent::ClipboardPaste(text) | TextEvent::Ime(Ime::Commit(text)) => {
                self.replace(text)
            }
            TextEvent::Keyboard(event) if event.state == KeyState::Down => {
                let shift = event.modifiers.shift();
                let shortcut =
                    event.modifiers.meta() || (event.modifiers.ctrl() && !event.modifiers.alt());
                let len = self.value.borrow().chars().count();
                match &event.key {
                    Key::Character(c) if shortcut && c.eq_ignore_ascii_case("a") => {
                        self.anchor = 0;
                        self.move_to(len, true);
                    }
                    Key::Character(_) if shortcut => return false,
                    Key::Character(c) => self.replace(c),
                    Key::Named(NamedKey::Home) => self.move_to(0, shift),
                    Key::Named(NamedKey::End) => self.move_to(len, shift),
                    Key::Named(NamedKey::ArrowLeft) => {
                        self.move_to(self.cursor.saturating_sub(1), shift)
                    }
                    Key::Named(NamedKey::ArrowRight) => {
                        self.move_to((self.cursor + 1).min(len), shift)
                    }
                    Key::Named(key @ (NamedKey::Backspace | NamedKey::Delete)) => {
                        if self.anchor == self.cursor {
                            self.anchor = if *key == NamedKey::Backspace {
                                self.cursor.saturating_sub(1)
                            } else {
                                (self.cursor + 1).min(len)
                            };
                        }
                        self.replace("");
                    }
                    _ => return false,
                }
            }
            _ => return false,
        }
        true
    }
}

impl Widget for Password {
    type Action = ();
    fn accepts_focus(&self) -> bool {
        true
    }
    fn accepts_text_input(&self) -> bool {
        true
    }
    fn register_children(&mut self, _: &mut RegisterCtx<'_>) {}
    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if let PointerEvent::Down(event) = event {
            ctx.request_focus();
            let x = ctx.local_position(event.state.position).x;
            let index = self.offset + ((x - PAD) / STEP).round() as usize;
            let len = self.value.borrow().chars().count();
            self.move_to(index.min(len), event.state.modifiers.shift());
            ctx.request_paint_only();
            ctx.set_handled();
        }
    }
    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        if self.edit(event) {
            ctx.request_render();
            ctx.set_handled();
        }
    }
    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _: &mut PropertiesMut<'_>, _: &Update) {
        ctx.request_paint_only();
    }
    fn measure(
        &mut self,
        _: &mut MeasureCtx<'_>,
        _: &PropertiesRef<'_>,
        axis: Axis,
        _: LenReq,
        _: Option<Length>,
    ) -> Length {
        Length::px(if axis == Axis::Horizontal { 180. } else { 30. })
    }
    fn layout(&mut self, _: &mut LayoutCtx<'_>, _: &PropertiesRef<'_>, size: Size) {
        self.size = size;
        self.scroll();
    }
    fn paint(&mut self, ctx: &mut PaintCtx<'_>, _: &PropertiesRef<'_>, painter: &mut Painter<'_>) {
        let bounds = self.size.to_rect();
        let focus = ctx.is_focus_target();
        painter
            .fill(
                bounds,
                if focus {
                    Color::from_rgb8(64, 137, 238)
                } else {
                    Color::from_rgb8(128, 128, 128)
                },
            )
            .draw();
        painter
            .fill(bounds.inset(-1.), Color::from_rgb8(30, 33, 40))
            .draw();
        let count = self.value.borrow().chars().count();
        let y = bounds.height() / 2.;
        let selection = self.anchor.min(self.cursor)..self.anchor.max(self.cursor);
        for i in self.offset..count.min(self.offset + self.capacity()) {
            let x = PAD + (i - self.offset) as f64 * STEP;
            if focus && selection.contains(&i) {
                painter
                    .fill(
                        Rect::new(x, y - 9., x + STEP, y + 9.),
                        Color::from_rgb8(40, 98, 180),
                    )
                    .draw();
            }
            painter
                .fill(Circle::new((x + STEP / 2., y), 3.), Color::WHITE)
                .draw();
        }
        if focus {
            let x = PAD + (self.cursor - self.offset) as f64 * STEP;
            painter
                .fill(Rect::new(x, y - 8., x + 1., y + 8.), Color::WHITE)
                .draw();
        }
    }
    fn accessibility_role(&self) -> Role {
        Role::PasswordInput
    }
    fn accessibility(&mut self, _: &mut AccessCtx<'_>, _: &PropertiesRef<'_>, node: &mut Node) {
        node.set_value("•".repeat(self.value.borrow().chars().count()));
    }
}
