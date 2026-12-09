//! Nodexity's Minecraft launcher, without any UI toolkit. The app calls [`Launcher::call`] with a
//! command name and JSON arguments and gets JSON back; slow jobs run on their own threads and
//! report through the `emit` function given at the start.
pub mod hash;
pub mod http;
pub mod args;
pub mod manifest;
pub mod install;
pub mod layout;
pub mod instances;
pub mod loaders;
pub mod modrinth;
pub mod mrpack;
pub mod content;
pub mod auth;
pub mod commands;
pub mod engine;
pub mod vault;

pub use engine::{Emit, Launcher, EVENT};
