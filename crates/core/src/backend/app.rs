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
    source: Source,
}

enum Source {
    World(SnowWorld),
    // The bound world is a read-only projection, invalidated before any edit.
    View {
        instance: SnowComponentInstance,
        data: crate::Data,
        bound: std::sync::OnceLock<SnowWorld>,
    },
}

impl SnowApp {
    pub fn new(world: SnowWorld) -> Self {
        Self {
            source: Source::World(world),
        }
    }

    pub fn instance(&self) -> Option<&SnowComponentInstance> {
        match &self.source {
            Source::View { instance, .. } => Some(instance),
            Source::World(_) => None,
        }
    }

    pub fn instance_mut(&mut self) -> Option<&mut SnowComponentInstance> {
        match &mut self.source {
            Source::View {
                instance, bound, ..
            } => {
                bound.take();
                Some(instance)
            }
            Source::World(_) => None,
        }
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
        Self {
            source: Source::View {
                instance: view,
                data: Default::default(),
                bound: Default::default(),
            },
        }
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
        self.source = Source::World(world);
    }

    pub fn mount_component(&mut self, component: SnowComponent) {
        *self = Self::from_component(component);
    }

    pub fn mount_library_world(&mut self, world: World) {
        self.mount(world.into());
    }

    pub fn set_root(&mut self, root: SnowNode) {
        self.mount(SnowWorld::new(root));
    }

    pub fn world(&self) -> &SnowWorld {
        match &self.source {
            Source::World(world) => world,
            Source::View {
                instance,
                data,
                bound,
            } => bound.get_or_init(|| SnowWorld {
                root: instance.bind_state(),
                data: data.clone(),
            }),
        }
    }

    pub fn update(&mut self, message: &SnowMessage) {
        for update in message.to_updates() {
            self.update_view(&update);
        }
    }

    pub fn dispatch_action(&mut self, action: &SnowAction) {
        self.update_view(&action.to_update());
    }

    pub fn update_view(&mut self, update: &SnowUpdate) {
        match &mut self.source {
            Source::World(world) => world.apply_update(update),
            Source::View {
                instance, bound, ..
            } => {
                bound.take();
                instance.apply_update(update);
            }
        }
    }

    pub fn handle_event(&mut self, message: &SnowMessage) {
        self.update(message);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn render(&mut self) -> masonry::core::NewWidget<masonry::widgets::Flex> {
        masonry_backend::MasonryAdapter::new().build_world(self.world())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_library_world(&mut self) -> masonry::core::NewWidget<masonry::widgets::Flex> {
        let world: World = self.world().clone().into();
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
