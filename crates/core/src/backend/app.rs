#[cfg(not(target_arch = "wasm32"))]
use super::masonry_backend;
use super::{
    SnowAction, SnowComponent, SnowComponentInstance, SnowMessage, SnowNode, SnowUpdate, SnowWorld,
};
use crate::World;
use std::collections::HashMap;

pub struct SnowRuntime {
    #[cfg(not(target_arch = "wasm32"))]
    adapter: masonry_backend::MasonryAdapter,
    #[cfg(target_arch = "wasm32")]
    world: SnowWorld,
}

impl SnowRuntime {
    pub fn new() -> Self {
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            adapter: masonry_backend::MasonryAdapter::new(),
            #[cfg(target_arch = "wasm32")]
            world: SnowWorld::default(),
        }
    }

    pub fn mount(&mut self, world: SnowWorld) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.adapter.set_world(world);
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.world = world;
        }
    }

    pub fn mount_component(&mut self, component: SnowComponent) {
        self.mount(SnowWorld::new(component.into_node()));
    }

    pub fn set_root(&mut self, root: SnowNode) {
        self.mount(SnowWorld::new(root));
    }

    pub fn world(&self) -> &SnowWorld {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.adapter.world()
        }
        #[cfg(target_arch = "wasm32")]
        {
            &self.world
        }
    }

    pub fn dispatch(&mut self, message: &SnowMessage) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.adapter.handle_message(message);
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.world.apply_message(message);
        }
    }

    pub fn update(&mut self, message: &SnowMessage) {
        self.dispatch(message);
    }

    pub fn handle_event(&mut self, message: &SnowMessage) {
        self.update(message);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn render(&mut self) -> masonry::core::NewWidget<masonry::widgets::Flex> {
        self.adapter.render()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn step(
        &mut self,
        message: &SnowMessage,
    ) -> masonry::core::NewWidget<masonry::widgets::Flex> {
        self.update(message);
        self.render()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn run(
        &mut self,
        message: &SnowMessage,
    ) -> masonry::core::NewWidget<masonry::widgets::Flex> {
        self.step(message)
    }
}

impl Default for SnowRuntime {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, Default)]
pub struct SnowView {
    pub component: SnowComponent,
    pub state: HashMap<u64, String>,
}

impl SnowView {
    pub fn new(component: SnowComponent) -> Self {
        let mut state = HashMap::new();
        Self::collect_state(&component, &mut state);
        Self { component, state }
    }

    fn collect_state(component: &SnowComponent, state: &mut HashMap<u64, String>) {
        match component {
            SnowComponent::Text { text, id } | SnowComponent::Button { text, id } => {
                state.insert(*id, text.clone());
            }
            SnowComponent::Row { children }
            | SnowComponent::Column { children }
            | SnowComponent::Box { children, .. } => {
                for child in children {
                    Self::collect_state(child, state);
                }
            }
        }
    }

    pub fn set_text(&mut self, id: u64, text: impl Into<String>) {
        self.state.insert(id, text.into());
    }

    pub fn apply_update(&mut self, update: &SnowUpdate) {
        match update {
            SnowUpdate::SetText { id, text } | SnowUpdate::SetButtonText { id, text } => {
                self.state.insert(*id, text.clone());
            }
        }
    }

    pub fn apply_message(&mut self, message: &SnowMessage) {
        for update in message.to_updates() {
            self.apply_update(&update);
        }
    }

    pub fn update_text(&mut self, id: u64, text: impl Into<String>) {
        self.apply_update(&SnowUpdate::SetText {
            id,
            text: text.into(),
        });
    }

    pub fn update_button_text(&mut self, id: u64, text: impl Into<String>) {
        self.apply_update(&SnowUpdate::SetButtonText {
            id,
            text: text.into(),
        });
    }

    pub fn bind_state_to_node(&self) -> SnowNode {
        let mut node = self.component.clone().into_node();
        for (id, text) in &self.state {
            node.set_text_by_id(*id, text.clone());
        }
        node
    }

    pub fn into_node(self) -> SnowNode {
        self.bind_state_to_node()
    }
}

pub struct SnowApp {
    runtime: SnowRuntime,
    view: Option<SnowView>,
    instance: Option<SnowComponentInstance>,
}

impl SnowApp {
    pub fn new(world: SnowWorld) -> Self {
        let mut runtime = SnowRuntime::new();
        runtime.mount(world);
        Self {
            runtime,
            view: None,
            instance: None,
        }
    }

    pub fn instance(&self) -> Option<&SnowComponentInstance> {
        self.instance.as_ref()
    }

    pub fn instance_mut(&mut self) -> Option<&mut SnowComponentInstance> {
        self.instance.as_mut()
    }

    pub fn from_root(root: SnowNode) -> Self {
        Self::with_root(root)
    }

    pub fn from_component(component: SnowComponent) -> Self {
        let view = SnowView::new(component.clone());
        let root = component.clone().into_node();
        let instance = SnowComponentInstance::new(component);
        let mut app = Self::with_root(root);
        app.view = Some(view);
        app.instance = Some(instance);
        app
    }

    pub fn from_library_world(world: World) -> Self {
        let root = world.root.clone().into();
        let mut app = Self::with_root(root);
        app.runtime.mount(world.clone().into());
        app
    }

    pub fn from_world(world: World) -> Self {
        Self::from_library_world(world)
    }

    pub fn with_world(world: World) -> Self {
        Self::from_world(world)
    }

    pub fn from_view(view: SnowView) -> Self {
        let root = view.clone().into_node();
        let instance = SnowComponentInstance::new(view.component.clone());
        let mut app = Self::with_root(root);
        app.view = Some(view);
        app.instance = Some(instance);
        app
    }

    pub fn with_root(root: SnowNode) -> Self {
        Self::new(SnowWorld::new(root))
    }

    pub fn with_component(component: SnowComponent) -> Self {
        Self::from_component(component)
    }

    pub fn with_view(view: SnowView) -> Self {
        Self::from_view(view)
    }

    pub fn mount(&mut self, world: SnowWorld) {
        self.runtime.mount(world);
        self.view = None;
        self.instance = None;
    }

    pub fn mount_component(&mut self, component: SnowComponent) {
        self.runtime.mount_component(component.clone());
        self.view = Some(SnowView::new(component.clone()));
        self.instance = Some(SnowComponentInstance::new(component));
    }

    pub fn mount_library_world(&mut self, world: World) {
        self.runtime.mount(world.clone().into());
        self.view = None;
        self.instance = None;
    }

    pub fn set_root(&mut self, root: SnowNode) {
        self.runtime.set_root(root);
        self.view = None;
        self.instance = None;
    }

    pub fn world(&self) -> &SnowWorld {
        self.runtime.world()
    }

    pub fn update(&mut self, message: &SnowMessage) {
        if let Some(view) = self.view.as_mut() {
            view.apply_message(message);
            if let Some(instance) = self.instance.as_mut() {
                instance.component = view.component.clone();
                instance.state = view.state.clone();
            }
            self.runtime.set_root(view.clone().into_node());
        }
        if let Some(instance) = self.instance.as_mut() {
            for update in message.to_updates() {
                match update {
                    SnowUpdate::SetText { id, text } | SnowUpdate::SetButtonText { id, text } => {
                        instance.update_text(id, text);
                    }
                }
            }
        }
        self.runtime.update(message);
    }

    pub fn dispatch_action(&mut self, action: &SnowAction) {
        let update = action.to_update();

        if let Some(view) = self.view.as_mut() {
            view.apply_update(&update);
            if let Some(instance) = self.instance.as_mut() {
                instance.component = view.component.clone();
                instance.state = view.state.clone();
            }
            self.runtime.set_root(view.clone().into_node());
        }

        if let Some(instance) = self.instance.as_mut() {
            match &update {
                SnowUpdate::SetText { id, text } | SnowUpdate::SetButtonText { id, text } => {
                    instance.update_text(*id, text.clone());
                }
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.runtime.adapter.apply_update(&update);
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.runtime.world.apply_update(&update);
        }
    }

    pub fn update_view(&mut self, update: &SnowUpdate) {
        if let Some(view) = self.view.as_mut() {
            view.apply_update(update);
            if let Some(instance) = self.instance.as_mut() {
                instance.component = view.component.clone();
                instance.state = view.state.clone();
            }
            self.runtime.set_root(view.clone().into_node());
        }
    }

    pub fn handle_event(&mut self, message: &SnowMessage) {
        self.update(message);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn render(&mut self) -> masonry::core::NewWidget<masonry::widgets::Flex> {
        self.runtime.render()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_library_world(&mut self) -> masonry::core::NewWidget<masonry::widgets::Flex> {
        let world: World = self.runtime.world().clone().into();
        self.runtime.adapter.render_library_world(&world)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn step(
        &mut self,
        message: &SnowMessage,
    ) -> masonry::core::NewWidget<masonry::widgets::Flex> {
        self.runtime.step(message)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn run(
        &mut self,
        message: &SnowMessage,
    ) -> masonry::core::NewWidget<masonry::widgets::Flex> {
        self.runtime.run(message)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn launch(
        &mut self,
        message: &SnowMessage,
    ) -> masonry::core::NewWidget<masonry::widgets::Flex> {
        self.run(message)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn start(
        &mut self,
        message: &SnowMessage,
    ) -> masonry::core::NewWidget<masonry::widgets::Flex> {
        self.run(message)
    }
}
