//! The server library: header, totals, search and one card per server.
mod card;
mod create;
mod create_view;
mod java;
mod stats;

use crate::state::{use_app, Server};
use card::ServerCard;
use create::CreateServerButton;
use java::JavaStatusIndicator;
use leptos::prelude::*;
use stats::AggregateStatsPanel;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
enum Shown {
    Loading,
    Empty,
    NoMatch,
    Grid,
}

#[component]
pub fn ServerList(on_open: Callback<String>) -> impl IntoView {
    let app = use_app();
    let search = RwSignal::new(String::new());
    let scrolling = StoredValue::new(false);
    let scroll_timer = StoredValue::new(None::<TimeoutHandle>);
    let scrolled = move || {
        scrolling.set_value(true);
        if let Some(old) = scroll_timer.get_value() {
            old.clear();
        }
        scroll_timer.set_value(set_timeout_with_handle(move || { scrolling.try_set_value(false); }, Duration::from_millis(200)).ok());
    };
    on_cleanup(move || {
        if let Some(Some(timer)) = scroll_timer.try_get_value() {
            timer.clear();
        }
    });

    let filtered = Memo::new(move |_| {
        let wanted = search.get().trim().to_lowercase();
        app.servers.with(|all| {
            all.iter()
                .filter(|s| format!("{} {} {}", s.name, s.version, s.status).to_lowercase().contains(&wanted))
                .cloned()
                .collect::<Vec<Server>>()
        })
    });
    let has_servers = Memo::new(move |_| app.servers_loaded.get() && app.servers.with(|s| !s.is_empty()));
    let shown = Memo::new(move |_| {
        if !app.servers_loaded.get() {
            Shown::Loading
        } else if app.servers.with(Vec::is_empty) {
            Shown::Empty
        } else if filtered.with(Vec::is_empty) {
            Shown::NoMatch
        } else {
            Shown::Grid
        }
    });

    view! {
        <div class="app-page app-dashboard h-full overflow-y-auto p-8 custom-scrollbar" on:scroll=move |_| scrolled() on:wheel=move |_| scrolled()>
            <div class="app-page-header fade-in">
                <div class="flex items-center justify-between mb-4">
                    <div>
                        <span class="app-eyebrow">"WORKSPACE OVERVIEW"</span>
                        <h1 class="text-3xl font-semibold text-text-primary font-mono mb-2">"Your servers"</h1>
                        <p class="text-text-secondary font-mono text-sm">"Start a server, open its overview, and find everything you need to join and manage your world."</p>
                    </div>
                    <div class="flex items-center gap-4">
                        <JavaStatusIndicator />
                        <CreateServerButton />
                    </div>
                </div>
            </div>

            {move || has_servers.get().then(|| view! {
                <AggregateStatsPanel scrolling=scrolling />
                <div class="app-library-toolbar">
                    <div>
                        <span class="app-eyebrow">"SERVER LIBRARY"</span>
                        <p>
                            {move || app.servers.with(Vec::len)} " " {move || if app.servers.with(Vec::len) == 1 { "server" } else { "servers" }}
                            <span>"·"</span>
                            {move || app.servers.with(|all| all.iter().filter(|s| s.status == "RUNNING").count())} " running"
                        </p>
                    </div>
                    <label class="app-search">
                        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
                            <circle cx="10" cy="10" r="6" />
                            <path d="m15 15 5 5" />
                        </svg>
                        <input type="search" aria-label="Find a server" placeholder="Find a server…" prop:value=move || search.get()
                            on:input=move |e| search.set(event_target_value(&e)) />
                    </label>
                </div>
            })}

            {move || match shown.get() {
                Shown::Loading => view! {
                    <div class="system-card p-8 text-center fade-in">
                        <div class="text-text-muted font-mono text-sm">"Loading servers..."</div>
                    </div>
                }.into_any(),
                Shown::Empty => view! {
                    <div class="system-card app-empty-state p-12 text-center fade-in">
                        <div class="mb-6">
                            <div class="app-empty-icon" aria-hidden="true">"◇"</div>
                            <h2 class="text-xl font-semibold text-text-primary font-mono mb-2">"Your next world starts here"</h2>
                            <p class="text-text-muted font-mono text-sm mb-6">"Choose Create server for guided setup. Nodexity prepares the files, then shows you how to join Minecraft."</p>
                        </div>
                        <CreateServerButton />
                    </div>
                }.into_any(),
                Shown::NoMatch => view! {
                    <div class="system-card app-empty-state">
                        <h2>"No matching servers"</h2>
                        <p>"Try a different name, version, or status."</p>
                        <button class="btn-secondary" on:click=move |_| search.set(String::new())>"Clear search"</button>
                    </div>
                }.into_any(),
                Shown::Grid => view! {
                    <div class="app-server-grid">
                        <For each=move || filtered.get() key=|s| s.id.clone() children=move |first: Server| {
                            let id = first.id.clone();
                            let index = filtered.with_untracked(|all| all.iter().position(|s| s.id == id).unwrap_or(0));
                            // Follows this server's latest state; keeps the last one while it is being removed.
                            let server = Memo::new(move |previous: Option<&Server>| {
                                app.servers
                                    .with(|all| all.iter().find(|s| s.id == id).cloned())
                                    .or_else(|| previous.cloned())
                                    .unwrap_or_else(|| first.clone())
                            });
                            view! {
                                <div class="fade-in" style=format!("animation-delay: {}ms", index * 50)>
                                    <ServerCard server=server on_open=on_open />
                                </div>
                            }
                        } />
                    </div>
                }.into_any(),
            }}
        </div>
    }
}
