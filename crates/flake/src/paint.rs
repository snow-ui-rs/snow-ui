//! Renderer-neutral paint primitives and retained scenes.
mod scene;
use crate::WidgetId;
pub use scene::PaintScene;

/// Axis-aligned rectangle in logical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    fn intersects_or_touches(self, other: Self) -> bool {
        self.x <= other.x + other.width
            && other.x <= self.x + self.width
            && self.y <= other.y + other.height
            && other.y <= self.y + self.height
    }

    fn union(self, other: Self) -> Self {
        let left = self.x.min(other.x);
        let top = self.y.min(other.y);
        let right = (self.x + self.width).max(other.x + other.width);
        let bottom = (self.y + self.height).max(other.y + other.height);
        Self {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        }
    }
}

/// Linear RGBA color with components in the `0.0..=1.0` range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

impl Color {
    pub const TRANSPARENT: Self = Self::rgba(0.0, 0.0, 0.0, 0.0);

    pub const fn rgba(red: f32, green: f32, blue: f32, alpha: f32) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }
}

/// A retained solid rectangle in the native paint scene.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaintNode {
    pub id: WidgetId,
    pub bounds: Rect,
    pub color: Color,
    pub z_index: i32,
}

/// Border drawn inside a rounded rectangle's bounds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Border {
    pub width: f32,
    pub color: Color,
}

/// Soft shadow drawn behind a rounded rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur_radius: f32,
    pub color: Color,
}

/// Vertical face shading that gives a rounded rectangle a raised appearance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bevel {
    /// Brightening/darkening strength, clamped to `0.0..=1.0` by the renderer.
    pub intensity: f32,
}

/// A retained rounded rectangle with an optional inside border.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundedRectNode {
    pub id: WidgetId,
    pub bounds: Rect,
    pub corner_radius: f32,
    pub color: Color,
    pub border: Option<Border>,
    pub shadow: Option<Shadow>,
    pub bevel: Option<Bevel>,
    pub z_index: i32,
}

impl RoundedRectNode {
    pub(crate) fn visual_bounds(self) -> Rect {
        let Some(shadow) = self.shadow else {
            return self.bounds;
        };
        let offset_x = if shadow.offset_x.is_finite() {
            shadow.offset_x
        } else {
            0.0
        };
        let offset_y = if shadow.offset_y.is_finite() {
            shadow.offset_y
        } else {
            0.0
        };
        let blur_radius = if shadow.blur_radius.is_finite() {
            shadow.blur_radius.max(0.0)
        } else {
            0.0
        };
        let outset = blur_radius * 3.0 + 1.0;
        Rect {
            x: self.bounds.x + offset_x - outset,
            y: self.bounds.y + offset_y - outset,
            width: self.bounds.width + outset * 2.0,
            height: self.bounds.height + outset * 2.0,
        }
    }
}

/// A retained text run in the native paint scene.
#[derive(Debug, Clone, PartialEq)]
pub struct TextNode {
    pub id: WidgetId,
    pub text: String,
    pub bounds: Rect,
    pub font_size: f32,
    pub line_height: f32,
    pub color: Color,
    pub z_index: i32,
}

/// A renderer-neutral solid-rectangle draw command.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FillRect {
    pub id: WidgetId,
    pub bounds: Rect,
    pub color: Color,
    pub z_index: i32,
}

/// The work required to paint one frame.
#[derive(Debug, Default, PartialEq)]
pub struct PaintFrame {
    pub full: bool,
    pub damage: Vec<Rect>,
    pub commands: Vec<FillRect>,
    pub rounded_rects: Vec<RoundedRectNode>,
    pub text: Vec<TextNode>,
}

#[cfg(test)]
mod tests;
