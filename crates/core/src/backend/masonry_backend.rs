use super::{SnowMessage, SnowNode, SnowState, SnowUpdate, SnowWorld};
use masonry::core::{ErasedAction, NewWidget, WidgetId};
use masonry::widgets::{Button, ButtonPress, Flex, Label};

pub struct MasonryAdapter {
    routes: std::sync::Mutex<Vec<(WidgetId, u64)>>,
    state: SnowState,
    world: SnowWorld,
}

impl MasonryAdapter {
    pub fn state(&self) -> &SnowState {
        &self.state
    }

    pub fn new() -> Self {
        Self {
            routes: Default::default(),
            state: SnowState::default(),
            world: SnowWorld::default(),
        }
    }

    pub fn set_world(&mut self, world: SnowWorld) {
        self.routes.get_mut().unwrap().clear();
        self.world = world;
        self.sync_state_from_world();
    }

    pub fn world(&self) -> &SnowWorld {
        &self.world
    }

    pub fn set_text(&mut self, id: u64, text: impl Into<String>) {
        self.state.set(id, text);
        self.world.root.set_button_text(id, self.state.get(id, ""));
    }

    pub fn sync_state_from_world(&mut self) {
        self.state.values.clear();
        super::SnowComponentInstance::collect_state(&self.world.root, &mut self.state.values);
    }

    pub fn apply_update(&mut self, update: &SnowUpdate) {
        self.world.apply_update(update);
        self.sync_state_from_world();
    }

    pub fn build_world(&self, world: &SnowWorld) -> NewWidget<Flex> {
        let mut routes = Vec::new();
        let root = NewWidget::new(self.build_node(&world.root, &mut routes));
        *self.routes.lock().unwrap() = routes;
        root
    }

    pub fn handle_message(&mut self, message: &SnowMessage) {
        self.world.apply_message(message);
        self.sync_state_from_world();
    }

    pub fn render(&mut self) -> NewWidget<Flex> {
        self.sync_state_from_world();
        self.build_world(&self.world)
    }

    pub fn render_library_world(&mut self, world: &crate::object::World) -> NewWidget<Flex> {
        let mut routes = Vec::new();
        let root = Self::mount_object(&world.root, &mut routes);
        *self.routes.get_mut().unwrap() = routes;
        root
    }

    pub fn apply_message_and_rebuild(
        &mut self,
        world: &SnowWorld,
        message: &SnowMessage,
    ) -> NewWidget<Flex> {
        let previous = self.world.clone();
        self.world.reconcile(world);
        self.handle_message(message);
        let changed = self.world.root.reconcile(&previous.root);
        self.world.root = changed;
        self.render()
    }

    fn mount_object(object: &crate::Object, routes: &mut Vec<(WidgetId, u64)>) -> NewWidget<Flex> {
        let mut region = crate::mount::Region::default();
        let widget = object.mount_native(&mut region);
        region.find(&mut |part| {
            routes.extend(
                part.platform
                    .clicks
                    .iter()
                    .map(|(source, id)| (*source, id.update_id())),
            );
            None::<()>
        });
        widget
    }

    fn build_node(&self, node: &SnowNode, routes: &mut Vec<(WidgetId, u64)>) -> Flex {
        match node {
            SnowNode::Widget(object) => {
                Flex::column().with_fixed(Self::mount_object(object, routes))
            }
            SnowNode::Text { text, id } => {
                let display = self.state.get(*id, text);
                let mut column = Flex::column();
                column = column.with_fixed(NewWidget::new(Label::new(display.as_str())));
                column
            }
            SnowNode::Button { text, id } => {
                let display = self.state.get(*id, text);
                let mut column = Flex::column();
                let button = NewWidget::new(Button::with_text(display.as_str()));
                routes.push((button.id(), *id));
                column = column.with_fixed(button);
                column
            }
            SnowNode::Row { children } => {
                let mut row = Flex::row();
                for child in children {
                    let child_widget = NewWidget::new(self.build_node(child, routes));
                    row = row.with_fixed(child_widget);
                }
                row
            }
            SnowNode::Column { children } => {
                let mut column = Flex::column();
                for child in children {
                    let child_widget = NewWidget::new(self.build_node(child, routes));
                    column = column.with_fixed(child_widget);
                }
                column
            }
            SnowNode::Box { children, .. } => {
                let mut box_widget = Flex::column();
                for child in children {
                    let child_widget = NewWidget::new(self.build_node(child, routes));
                    box_widget = box_widget.with_fixed(child_widget);
                }
                box_widget
            }
        }
    }

    pub fn handle_button_click(&mut self, button_id: u64) -> SnowMessage {
        let current = self
            .state
            .values
            .get(&button_id)
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);
        let next = current + 1;
        self.state.set(button_id, next.to_string());
        SnowMessage::ButtonClicked {
            button_id,
            count: next,
        }
    }

    pub fn apply_message(&mut self, message: &SnowMessage) {
        self.world.apply_message(message);
        self.sync_state_from_world();
    }

    /// Resolve a Masonry action against the most recently built widget tree.
    /// Zero is reserved for broadcasts. Duplicate model IDs are ambiguous.
    pub fn dispatch_action(
        &mut self,
        source: WidgetId,
        action: &ErasedAction,
    ) -> Option<SnowMessage> {
        action.downcast_ref::<ButtonPress>()?;
        let routes = self.routes.get_mut().unwrap();
        let &(_, target) = routes.iter().find(|(widget, _)| *widget == source)?;
        if target == 0
            || routes
                .iter()
                .any(|&(widget, id)| widget != source && id == target)
        {
            return None;
        }
        Some(self.handle_button_click(target))
    }
}

impl Default for MasonryAdapter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press() -> ErasedAction {
        Box::new(ButtonPress { button: None })
    }

    #[test]
    fn dispatch_uses_the_current_native_button_identity() {
        let mut adapter = MasonryAdapter::new();
        let button = crate::Button::new("second");
        let second = button.id.update_id();
        let first = second + 1;
        adapter.set_world(SnowWorld::new(SnowNode::row(vec![
            SnowNode::button(first, "first"),
            SnowNode::Widget(Box::new(crate::Object::from(crate::Switch {
                children: vec![button.into()],
                ..Default::default()
            }))),
        ])));
        let root = adapter.render();
        let routes = adapter.routes.lock().unwrap().clone();
        let source = |id| routes.iter().find(|(_, target)| *target == id).unwrap().0;
        assert_eq!(adapter.dispatch_action(root.id(), &press()), None);
        let other: ErasedAction = Box::new(());
        assert_eq!(adapter.dispatch_action(source(second), &other), None);
        for id in [second, first] {
            assert_eq!(
                adapter.dispatch_action(source(id), &press()),
                Some(SnowMessage::ButtonClicked {
                    button_id: id,
                    count: 1
                })
            );
        }
        let _ = adapter.render();
        assert_eq!(adapter.dispatch_action(source(second), &press()), None);
        let current = adapter.routes.lock().unwrap()[0].0;
        adapter.set_world(SnowWorld::default());
        assert_eq!(adapter.dispatch_action(current, &press()), None);
    }

    #[test]
    fn ambiguous_or_broadcast_targets_never_dispatch() {
        let mut adapter = MasonryAdapter::new();
        let _ = adapter.build_world(&SnowWorld::new(SnowNode::column(vec![
            SnowNode::button(0, "broadcast"),
            SnowNode::button(7, "a"),
            SnowNode::button(7, "b"),
        ])));
        let routes = adapter.routes.lock().unwrap().clone();
        assert_eq!(routes.len(), 3);
        for (source, _) in routes {
            assert_eq!(adapter.dispatch_action(source, &press()), None);
        }
    }
}
