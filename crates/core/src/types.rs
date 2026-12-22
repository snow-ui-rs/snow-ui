use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_WIDGET_ID: AtomicU64 = AtomicU64::new(1);

/// Stable identity for an interactive Snow UI control.
///
/// IDs are allocated monotonically and are preserved when a control is cloned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WidgetId(u64, Option<std::num::NonZeroU64>);

impl WidgetId {
    /// Allocate a new control identity.
    pub fn new() -> Self {
        Self(NEXT_WIDGET_ID.fetch_add(1, Ordering::Relaxed), None)
    }

    // Model IDs are local to a SnowNode tree. Keep their update addresses
    // separate from the process-wide IDs used to dispatch click callbacks.
    pub(crate) fn from_model(id: u64) -> Self {
        Self(Self::new().0, std::num::NonZeroU64::new(id))
    }

    pub(crate) fn has_model_id(self) -> bool {
        self.1.is_some()
    }

    /// Address for SnowUpdate, preserving an explicit nonzero model ID.
    pub fn update_id(self) -> u64 {
        self.1.map_or(self.0, std::num::NonZeroU64::get)
    }

    /// Return the numeric value of this identity.
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl Default for WidgetId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Size {
    Content,
    Pixels(f64),
    ViewportWidth,
    ViewportHeight,
}

pub const VIEWPORT_WIDTH: Size = Size::ViewportWidth;
pub const VIEWPORT_HEIGHT: Size = Size::ViewportHeight;

#[derive(Debug, Clone, Copy)]
pub enum HAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy)]
pub enum VAlign {
    Top,
    Middle,
    Bottom,
}
