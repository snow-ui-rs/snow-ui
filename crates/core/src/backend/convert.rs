use super::{SnowComponent, SnowNode, SnowWorld};
use crate::elements::{Button, Text};
use crate::layout::{Board, Row};
use crate::object::{Object, World};

impl From<SnowNode> for Object {
    fn from(node: SnowNode) -> Self {
        match node {
            SnowNode::Text { text, id } => {
                let leaked: &'static str = Box::leak(text.into_boxed_str());
                Object::from(Text {
                    id: crate::WidgetId::from_model(id),
                    text: leaked,
                    ..Text::default()
                })
            }
            SnowNode::Button { text, id } => {
                let leaked: &'static str = Box::leak(text.into_boxed_str());
                Object::from(Button {
                    text: leaked,
                    id: crate::WidgetId::from_model(id),
                })
            }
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

impl From<SnowComponent> for Object {
    fn from(component: SnowComponent) -> Self {
        component.into_object()
    }
}

impl From<Object> for SnowNode {
    fn from(object: Object) -> Self {
        match object {
            Object::Element(crate::elements::Element::Board(board)) => SnowNode::Box {
                width: 0.0,
                height: 0.0,
                children: board.children.into_iter().map(SnowNode::from).collect(),
            },
            Object::Element(crate::elements::Element::Girl(_)) => {
                SnowNode::Column { children: vec![] }
            }
            Object::Element(crate::elements::Element::Card(card)) => SnowNode::Column {
                children: card.children.into_iter().map(SnowNode::from).collect(),
            },
            Object::Element(crate::elements::Element::Row(row)) => SnowNode::Row {
                children: row.children.into_iter().map(SnowNode::from).collect(),
            },
            Object::Element(crate::elements::Element::Text(text)) => SnowNode::Text {
                text: text.visible_text(),
                id: text.id.update_id(),
            },
            Object::Element(crate::elements::Element::Button(button)) => SnowNode::Button {
                text: button.text.to_string(),
                id: button.id.update_id(),
            },
            Object::Element(crate::elements::Element::Form(form)) => SnowNode::Column {
                children: form.children.into_iter().map(SnowNode::from).collect(),
            },
            Object::Element(crate::elements::Element::TextInput(input)) => SnowNode::Text {
                text: String::new(),
                id: input.id.update_id(),
            },
            Object::Element(crate::elements::Element::Switch(switch_)) => SnowNode::Column {
                children: switch_
                    .children
                    .get(switch_.active_index())
                    .cloned()
                    .map(SnowNode::from)
                    .into_iter()
                    .collect(),
            },
            Object::Element(crate::elements::Element::TextClock(clock)) => SnowNode::Text {
                text: clock.visible_text(),
                id: clock.id.update_id(),
            },
        }
    }
}

impl From<SnowWorld> for World {
    fn from(world: SnowWorld) -> Self {
        Self {
            root: world.root.into(),
            data: crate::data::Data::default(),
        }
    }
}

impl From<World> for SnowWorld {
    fn from(world: World) -> Self {
        Self::new(world.root.into())
    }
}
