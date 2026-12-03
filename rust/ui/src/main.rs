//! The Nodexity screens, in Rust.
mod api;
mod app;
mod detail;
mod discord;
mod graph;
mod javafit;
mod javaget;
mod parts;
mod servers;
mod settings;
mod setup;
mod sidebar;
mod state;
mod titlebar;
mod tunnels;
mod updates;
mod window;

fn main() {
    leptos::mount::mount_to_body(app::Root);
}
