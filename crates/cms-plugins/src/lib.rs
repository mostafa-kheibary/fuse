//! Fuse plugin system: sandboxed Lua 5.4 runtime, `cms` API, plugin manager and HTTP surface.
pub mod api;
pub mod entity;
pub mod http;
pub mod jobs;
pub mod manager;
pub mod manifest;
pub mod migrate;
pub mod runtime;
pub mod server;

pub use manager::{Health, PluginManager};
pub use manifest::Manifest;
pub use runtime::{Limits, PluginRuntime};

#[cfg(test)]
mod tests;
