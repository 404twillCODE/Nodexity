//! First start: the boot animation, the system scan and the setup wizard.
mod boot;
mod detection;
mod options;
mod progress;

pub use boot::*;
pub use detection::*;
pub use options::*;
pub use progress::*;

/// The operating system's "reduce motion" choice.
fn reduced_motion() -> bool {
    leptos::prelude::window().match_media("(prefers-reduced-motion: reduce)").ok().flatten().is_some_and(|m| m.matches())
}
