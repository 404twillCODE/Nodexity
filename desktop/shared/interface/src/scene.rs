//! The world behind every screen. It stays put while pages change: the camera moves along it, to
//! a different spot for each server, and the sky turns grey and bright when that server is off.
use crate::{app::Page, state::use_app};
use leptos::prelude::*;

/// Where the camera stands, in pixels from the middle.
fn camera(page: &Page) -> i32 {
    match page {
        Page::Home | Page::Servers => 0,
        Page::Settings => -260,
        Page::Discord => 230,
        Page::Tunnels => -130,
        #[cfg(feature = "launcher")]
        Page::Launcher => 150,
        #[cfg(feature = "ark")]
        Page::Ark => 0,
        Page::Server(name) => {
            let mixed = name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b.into()));
            (mixed % 600) as i32 - 300
        }
    }
}

#[component]
pub fn Scene(page: RwSignal<Page>) -> impl IntoView {
    let app = use_app();
    let stopped = Memo::new(move |_| page.with(|p| match p {
        Page::Server(name) => app.servers.with(|all| all.iter().any(|s| s.id == *name && s.status == "STOPPED")),
        _ => false,
    }));
    let running = Memo::new(move |_| app.servers.with(|all| page.with(|p| match p {
        Page::Server(name) => all.iter().any(|s| s.id == *name && s.status == "RUNNING"),
        _ => all.iter().any(|s| s.status == "RUNNING"),
    })));
    view! {
        <div class="scene" aria-hidden="true"
            class:is-home=move || page.with(|p| matches!(p, Page::Home | Page::Servers))
            class:is-day=move || stopped.get()
            class:is-alive=move || running.get()
            style=move || format!("--camera: {}px", page.with(camera))>
            <div class="sky"></div>
            <div class="sky is-bright"></div>
            <div class="layer stars"></div>
            <div class="orb"></div>
            <div class="layer clouds"></div>
            <div class="layer far"></div>
            <div class="layer mid"></div>
            <div class="layer near"></div>
            <div class="fireflies">{(0..14).map(|i| view! { <i style=format!("--i: {i}; left: {}%; top: {}%", (i * 37 + 11) % 100, 40 + (i * 53) % 45)></i> }).collect_view()}</div>
            <div class="shade"></div>
        </div>
    }
}
