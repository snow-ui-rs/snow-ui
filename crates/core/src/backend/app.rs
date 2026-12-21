use super::SnowView;
#[cfg(not(target_arch = "wasm32"))]
use super::masonry_backend;
use super::{
    SnowAction, SnowComponent, SnowComponentInstance, SnowMessage, SnowNode, SnowUpdate, SnowWorld,
};
use crate::World;

#[derive(Default)]
pub struct SnowRuntime {
    world: SnowWorld,
}

impl SnowRuntime {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mount(&mut self, world: SnowWorld) {
        self.world = world;
    }

    pub fn mount_component(&mut self, component: SnowComponent) {
        self.mount(SnowWorld::new(component.into_node()));
    }

    pub fn set_root(&mut self, root: SnowNode) {
        self.mount(SnowWorld::new(root));
    }

    pub fn world(&self) -> &SnowWorld {
        &self.world
    }

    pub fn apply_update(&mut self, update: &SnowUpdate) {
        self.world.apply_update(update);
    }

    pub fn dispatch(&mut self, message: &SnowMessage) {
        self.world.apply_message(message);
    }

    pub fn update(&mut self, message: &SnowMessage) {
        self.dispatch(message);
    }

    pub fn handle_event(&mut self, message: &SnowMessage) {
        self.update(message);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn render(&mut self) -> masonry::core::NewWidget<masonry::widgets::Flex> {
        masonry_backend::MasonryAdapter::new().build_world(&self.world)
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

pub struct SnowApp {
    runtime: SnowRuntime,
    instance: Option<SnowComponentInstance>,
}

impl SnowApp {
    pub fn new(world: SnowWorld) -> Self {
        let mut runtime = SnowRuntime::new();
        runtime.mount(world);
        Self {
            runtime,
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
        Self::from_view(SnowView::new(component))
    }

    pub fn from_library_world(world: World) -> Self {
        Self::new(world.into())
    }

    pub fn from_world(world: World) -> Self {
        Self::from_library_world(world)
    }

    pub fn with_world(world: World) -> Self {
        Self::from_world(world)
    }

    pub fn from_view(view: SnowView) -> Self {
        let mut app = Self::with_root(view.bind_state());
        app.instance = Some(view);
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
        self.instance = None;
    }

    pub fn mount_component(&mut self, component: SnowComponent) {
        self.runtime.mount_component(component.clone());
        self.instance = Some(SnowComponentInstance::new(component));
    }

    pub fn mount_library_world(&mut self, world: World) {
        self.runtime.mount(world.into());
        self.instance = None;
    }

    pub fn set_root(&mut self, root: SnowNode) {
        self.runtime.set_root(root);
        self.instance = None;
    }

    pub fn world(&self) -> &SnowWorld {
        self.runtime.world()
    }

    pub fn update(&mut self, message: &SnowMessage) {
        if let Some(instance) = &mut self.instance {
            instance.apply_message(message);
        }
        self.runtime.dispatch(message);
    }

    pub fn dispatch_action(&mut self, action: &SnowAction) {
        self.update_view(&action.to_update());
    }

    pub fn update_view(&mut self, update: &SnowUpdate) {
        if let Some(instance) = &mut self.instance {
            instance.apply_update(update);
        }
        self.runtime.apply_update(update);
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
        world.into_masonry_widget()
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
