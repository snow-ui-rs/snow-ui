//! Model, update and runtime APIs shared by Snow UI backends.

mod app;
mod component;
mod convert;
mod message;
mod node;

#[cfg(not(target_arch = "wasm32"))]
pub mod masonry_backend;

pub use app::{SnowApp, SnowRuntime};
pub use component::{SnowComponent, SnowComponentInstance, SnowView};
pub use message::{SnowAction, SnowMessage, SnowState, SnowUpdate};
pub use node::{SnowNode, SnowWorld};

#[cfg(test)]
mod tests;
