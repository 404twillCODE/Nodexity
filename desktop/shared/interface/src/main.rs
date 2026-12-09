//! The Nodexity screens, in Rust.
mod api;
#[cfg(feature = "ark")]
#[path = "../../../ark-server/screens/mod.rs"]
mod ark;
mod app;
mod detail;
mod discord;
mod fx;
mod graph;
mod home;
mod javafit;
mod javaget;
#[cfg(feature = "launcher")]
#[path = "../../../minecraft-launcher/screens/mod.rs"]
mod launcher;
mod layout;
mod look;
mod parts;
mod scene;
mod servers;
mod settings;
mod setup;
mod sidebar;
mod state;
mod titlebar;
mod tour;
mod tunnels;
mod updates;
mod window;

use leptos::prelude::{document, window};

fn main() {
    // For styles that differ on Linux.
    if window().navigator().user_agent().is_ok_and(|a| a.contains("Linux")) {
        if let Some(root) = document().document_element() {
            let _ = root.set_attribute("data-linux", "");
        }
    }
    leptos::mount::mount_to_body(app::Root);
}
