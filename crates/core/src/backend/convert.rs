use super::{SnowNode, SnowWorld};
use crate::elements::{Button, Text};
use crate::layout::{Board, Row};
use crate::object::{Object, World};

impl From<SnowNode> for Object {
    fn from(node: SnowNode) -> Self {
        match node {
            SnowNode::Widget(object) => *object,
            SnowNode::Text { text, id } => Object::from(Text {
                id: crate::WidgetId::from_model(id),
                text: text.into(),
                ..Text::default()
            }),
            SnowNode::Button { text, id } => Object::from(Button {
                text: text.into(),
                id: crate::WidgetId::from_model(id),
            }),
            SnowNode::Row { children } => Object::from(Row {
                children: children.into_iter().map(Object::from).collect(),
                ..Row::default()
            }),
            SnowNode::Column { children } => Object::from(Board {
                width: crate::Size::Content,
                height: crate::Size::Content,
                children: children.into_iter().map(Object::from).collect(),
                ..Board::default()
            }),
            SnowNode::Box {
                width,
                height,
                children,
            } => Object::from(Board {
                width: crate::Size::Pixels(width),
                height: crate::Size::Pixels(height),
                children: children.into_iter().map(Object::from).collect(),
                ..Board::default()
            }),
        }
    }
}

impl From<Object> for SnowNode {
    fn from(object: Object) -> Self {
        match object {
            Object::Element(crate::Element::Board(board)) => match (board.width, board.height) {
                (crate::Size::Content, crate::Size::Content) => {
                    Self::column(board.children.into_iter().map(Self::from).collect())
                }
                (crate::Size::Pixels(width), crate::Size::Pixels(height)) => Self::box_(
                    width,
                    height,
                    board.children.into_iter().map(Self::from).collect(),
                ),
                _ => Self::Widget(Box::new(board.into())),
            },
            Object::Element(crate::elements::Element::Row(row)) => SnowNode::Row {
                children: row.children.into_iter().map(SnowNode::from).collect(),
            },
            Object::Element(crate::elements::Element::Text(text))
                if text.id.has_model_id() && text.state.is_none() =>
            {
                SnowNode::Text {
                    text: text.visible_text(),
                    id: text.id.update_id(),
                }
            }
            Object::Element(crate::elements::Element::Button(button))
                if button.id.has_model_id() =>
            {
                SnowNode::Button {
                    text: button.text.to_string(),
                    id: button.id.update_id(),
                }
            }
            // Preserve live bindings, callbacks, input values and inactive branches.
            other => SnowNode::Widget(Box::new(other)),
        }
    }
}

impl From<SnowWorld> for World {
    fn from(world: SnowWorld) -> Self {
        Self {
            root: world.root.into(),
            data: world.data,
        }
    }
}

impl From<World> for SnowWorld {
    fn from(world: World) -> Self {
        Self {
            root: world.root.into(),
            data: world.data,
        }
    }
}
