use super::{SnowMessage, SnowNode, SnowState, SnowUpdate, SnowWorld};
use masonry::core::{ErasedAction, NewWidget};
use masonry::widgets::{Button, ButtonPress, Flex, Label};

pub struct MasonryAdapter {
    state: SnowState,
    world: SnowWorld,
}

impl MasonryAdapter {
    pub fn state(&self) -> &SnowState {
        &self.state
    }

    pub fn new() -> Self {
        Self {
            state: SnowState::default(),
            world: SnowWorld::default(),
        }
    }

    pub fn set_world(&mut self, world: SnowWorld) {
        self.world = world;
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
        self.state
            .values
            .extend(self.collect_text_values(&self.world.root));
    }

    pub fn apply_update(&mut self, update: &SnowUpdate) {
        self.world.apply_update(update);
        self.sync_state_from_world();
    }

    fn collect_text_values(&self, node: &SnowNode) -> Vec<(u64, String)> {
        let mut values = Vec::new();

        match node {
            SnowNode::Text { text, id } => values.push((*id, text.clone())),
            SnowNode::Button { text, id } => values.push((*id, text.clone())),
            SnowNode::Row { children }
            | SnowNode::Column { children }
            | SnowNode::Box { children, .. } => {
                for child in children {
                    values.extend(self.collect_text_values(child));
                }
            }
        }

        values
    }

    pub fn build_world(&self, world: &SnowWorld) -> NewWidget<Flex> {
        NewWidget::new(self.build_node(&world.root))
    }

    pub fn handle_message(&mut self, message: &SnowMessage) {
        for update in message.to_updates() {
            self.world.apply_update(&update);
            self.state.apply_update(&update);
        }
        self.sync_state_from_world();
    }

    pub fn render(&mut self) -> NewWidget<Flex> {
        self.sync_state_from_world();
        self.build_world(&self.world)
    }

    pub fn render_library_world(&mut self, world: &crate::object::World) -> NewWidget<Flex> {
        world.into_masonry_widget()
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

    fn build_node(&self, node: &SnowNode) -> Flex {
        match node {
            SnowNode::Text { text, id } => {
                let display = self.state.get(*id, text);
                let mut column = Flex::column();
                column = column.with_fixed(NewWidget::new(Label::new(display.as_str())));
                column
            }
            SnowNode::Button { text, id } => {
                let display = self.state.get(*id, text);
                let mut column = Flex::column();
                column = column.with_fixed(NewWidget::new(Button::with_text(display.as_str())));
                column
            }
            SnowNode::Row { children } => {
                let mut row = Flex::row();
                for child in children {
                    let child_widget = NewWidget::new(self.build_node(child));
                    row = row.with_fixed(child_widget);
                }
                row
            }
            SnowNode::Column { children } => {
                let mut column = Flex::column();
                for child in children {
                    let child_widget = NewWidget::new(self.build_node(child));
                    column = column.with_fixed(child_widget);
                }
                column
            }
            SnowNode::Box { children, .. } => {
                let mut box_widget = Flex::column();
                for child in children {
                    let child_widget = NewWidget::new(self.build_node(child));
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
        for update in message.to_updates() {
            self.world.apply_update(&update);
            self.state.apply_update(&update);
        }
        self.sync_state_from_world();
    }

    pub fn dispatch_action(&mut self, action: &ErasedAction) -> Option<SnowMessage> {
        if action.is::<ButtonPress>() {
            let target_button = self.world.button_ids().into_iter().next().unwrap_or(2);
            Some(self.handle_button_click(target_button))
        } else {
            None
        }
    }
}

impl Default for MasonryAdapter {
    fn default() -> Self {
        Self::new()
    }
}
