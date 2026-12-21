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
            SnowNode::Column { children } => Object::from(Row {
                children: children.into_iter().map(Object::from).collect(),
                ..Row::default()
            }),
            SnowNode::Box {
                width: _,
                height: _,
                children,
            } => Object::from(Board {
                id: crate::types::WidgetId::new(),
                width: crate::types::Size::ViewportWidth,
                height: crate::types::Size::ViewportHeight,
                h_align: crate::types::HAlign::Center,
                v_align: crate::types::VAlign::Middle,
                children: children.into_iter().map(Object::from).collect(),
            }),
        }
    }
}

impl From<Object> for SnowNode {
    fn from(object: Object) -> Self {
        match object {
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
