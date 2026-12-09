//! The start page: one card per part of Nodexity that this copy has, and what is going on in each.
use crate::{api, app::Page, state::use_app};
use leptos::{prelude::*, task::spawn_local};
use serde_json::json;

fn card(page: RwSignal<Page>, target: Page, part: &'static str, tone: &'static str, title: &'static str, line: &'static str, stat: Signal<String>, art: &'static str) -> AnyView {
    view! {
        <div class="hub-wrap">
        <button type="button" class=format!("hub-card is-{tone} press") on:click=move |_| page.set(target.clone())>
            <span class="hub-art" aria-hidden="true">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><path stroke-linecap="round" stroke-linejoin="round" d=art /></svg>
            </span>
            <span class="hub-text">
                <strong>{title}</strong>
                <span>{line}</span>
            </span>
            <span class="hub-stat">{move || stat.get()}</span>
            <span class="hub-go" aria-hidden="true">"Open"</span>
        </button>
        <button type="button" class="hub-pop press" title="Open in its own window" aria-label=format!("Open {title} in its own window")
            on:click=move |_| api::send("open_part_window", json!({ "part": part }))>
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 01-1 1H5a1 1 0 01-1-1V7a1 1 0 011-1h5" /></svg>
        </button>
        </div>
    }.into_any()
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

#[component]
pub fn HomeView(page: RwSignal<Page>) -> impl IntoView {
    let app = use_app();
    let running = Memo::new(move |_| app.servers.with(|all| all.iter().filter(|s| s.status == "RUNNING").count()));
    let servers = Signal::derive(move || {
        if !app.servers_loaded.get() { return "Loading…".to_string(); }
        let total = app.servers.with(Vec::len);
        match (total, running.get()) {
            (0, _) => "No servers yet".to_string(),
            (t, 0) => plural(t, "server", "servers"),
            (t, r) => format!("{}, {r} running", plural(t, "server", "servers")),
        }
    });
    #[allow(unused_mut, unused_variables)]
    let mut cards: Vec<AnyView> = Vec::new();
    if app.part_on("minecraft") {
        cards.push(card(page, Page::Servers, "minecraft", "green", "Minecraft servers",
            "Run Paper, Fabric, Forge and more on this computer.", servers, "M5 7h14v4H5zM5 13h14v4H5zM8 9h.01M8 15h.01"));
    }
    #[cfg(feature = "launcher")]
    if app.part_on("launcher") {
        let stat = RwSignal::new("Loading…".to_string());
        spawn_local(async move {
            let r = api::reply("launcher_call", json!({ "command": "instances", "args": {} })).await;
            let n = r["instances"].as_array().map(Vec::len);
            stat.try_set(match n { Some(0) => "No instances yet".into(), Some(n) => plural(n, "instance", "instances"), None => "Ready".into() });
        });
        cards.push(card(page, Page::Launcher, "play", "blue", "Play Minecraft",
            "Instances, one-click Play, and mods and modpacks from Modrinth.", stat.into(), "M8 5v14l11-7z"));
    }
    #[cfg(feature = "ark")]
    if app.part_on("ark") {
        let stat = RwSignal::new("Loading…".to_string());
        spawn_local(async move {
            let r = api::reply("ark_call", json!({ "name": "overview", "args": {} })).await;
            let n = r["servers"].as_array().map(Vec::len);
            stat.try_set(match n { Some(0) => "No servers yet".into(), Some(n) => plural(n, "server", "servers"), None => "Ready".into() });
        });
        cards.push(card(page, Page::Ark, "ark", "ember", "ARK servers",
            "Survival Evolved and Ascended, with backups, mods and a live console.", stat.into(), crate::ark::ICON));
    }
    let recent = Memo::new(move |_| if !app.part_on("minecraft") { Vec::new() } else { app.servers.with(|all| {
        let mut v: Vec<_> = all.iter().cloned().collect();
        v.sort_by_key(|s| s.status != "RUNNING");
        v.into_iter().take(4).collect::<Vec<_>>()
    }) });
    view! {
        <div class="hub custom-scrollbar">
            <header class="hub-head">
                <img src="/art/logo.png" alt="" draggable="false" />
                <div>
                    <h1>"Nodexity"</h1>
                    <p>"Everything you play and host, in one place."</p>
                </div>
                <button type="button" class="tour-start press" class:hidden=crate::app::in_part_window on:click=move |_| { if let Some(t) = use_context::<crate::tour::TourStart>() { t.0.set(true) } }>"Take a tour"</button>
            </header>
            <div class="hub-grid">{cards}</div>
            {move || (!recent.with(Vec::is_empty)).then(|| view! {
                <section class="hub-recent">
                    <h2>"Your Minecraft servers"</h2>
                    <div>
                        <For each=move || recent.get() key=|s| format!("{}{}", s.id, s.status) children=move |s| {
                            let id = s.id.clone();
                            view! {
                                <button type="button" class="hub-row press" on:click=move |_| page.set(Page::Server(id.clone()))>
                                    <i class=format!("dot is-{}", s.status.to_lowercase())></i>
                                    <span>{s.name.clone()}</span>
                                    <em>{format!("{} {}", s.server_type.clone().unwrap_or_default(), s.version).trim().to_string()}</em>
                                </button>
                            }
                        } />
                    </div>
                </section>
            })}
        </div>
    }
}
