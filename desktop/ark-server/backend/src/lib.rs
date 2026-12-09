//! ARK: Survival Evolved and Survival Ascended dedicated server manager.
//!
//! No UI toolkit in here. The app registers one command that forwards to [`api::call`].
pub mod api;
pub mod backup;
pub mod game;
pub mod ini;
pub mod launch;
pub mod logs;
pub mod machine;
pub mod manager;
pub mod mods;
pub mod rcon;
pub mod settings;
pub mod steamcmd;
pub mod store;

pub use manager::Ark;

/// The dinosaur pictures a server can have (drawn in the UI crate).
pub const DINOS: [&str; 12] = ["rex", "raptor", "tricer", "stego", "bronto", "ptero", "ankylo", "spino", "dilo", "para", "carno", "kentro"];
