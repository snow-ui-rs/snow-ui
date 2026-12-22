use crate::elements::Element;
use crate::object::Object;
use crate::types::{HAlign, Size, VAlign, VIEWPORT_HEIGHT, VIEWPORT_WIDTH, WidgetId};

#[derive(Debug, Clone)]
pub struct Board {
    pub id: WidgetId,
    pub width: Size,
    pub height: Size,
    pub h_align: HAlign,
    pub v_align: VAlign,
    pub children: Vec<Object>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Size {
    pub(crate) fn dimensions(width: Self, height: Self) -> masonry::properties::Dimensions {
        use masonry::{layout::Length, properties::Dimensions};
        let mut dims = Dimensions::AUTO;
        if let Self::Pixels(w) = width
            && let Some(px) = Length::try_px(w)
        {
            dims = dims.with_width(px);
        }
        if let Self::Pixels(h) = height
            && let Some(px) = Length::try_px(h)
        {
            dims = dims.with_height(px);
        }
        dims
    }
}

impl Default for Board {
    fn default() -> Self {
        Self {
            id: WidgetId::new(),
            width: VIEWPORT_WIDTH,
            height: VIEWPORT_HEIGHT,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
            children: vec![],
        }
    }
}

impl From<Board> for Element {
    fn from(board: Board) -> Self {
        Element::Board(board)
    }
}
