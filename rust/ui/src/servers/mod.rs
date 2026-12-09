//! Home: your servers standing in the landscape.
mod card;
mod create;
mod create_view;
mod java;

use crate::state::{use_app, Server};
use card::ServerCard;
pub use create::CreateServerButton;
use java::JavaStatusIndicator;
use leptos::prelude::*;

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

    let filtered = Memo::new(move |_| {
        let wanted = search.get().trim().to_lowercase();
        app.servers.with(|all| {
            all.iter()
                .filter(|s| format!("{} {} {}", s.name, s.version, s.status).to_lowercase().contains(&wanted))
                .cloned()
                .collect::<Vec<Server>>()
        })
    });
    // Searching only earns its space once the servers no longer fit at a glance.
    let many = Memo::new(move |_| app.servers.with(|s| s.len() > 6));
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

    let live = Memo::new(move |_| app.servers.with(|all| all.iter().filter(|s| s.status == "RUNNING").count()));
    let summary = move || {
        match live.get() {
            0 => "Nothing is running".to_string(),
            n => format!("{n} running"),
        }
    };

    view! {
        <div class="home custom-scrollbar">
            <div class="home-head">
                <div>
                    <h1>"Your servers"</h1>
                    <p class="home-count" class:is-live=move || { live.get() > 0 }><i></i>{summary}</p>
                </div>
                <div class="home-tools">
                    {move || (many.get() || !search.with(String::is_empty)).then(|| view! {
                        <label class="app-search">
                            <input type="search" aria-label="Find a server" placeholder="Find a server…" prop:value=move || search.get()
                                on:input=move |e| search.set(event_target_value(&e)) />
                        </label>
                    })}
                    // Only worth saying when there is none.
                    {move || app.java.with(|j| !j.is_null() && j["installed"] != true).then(|| view! { <JavaStatusIndicator /> })}
                </div>
            </div>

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
                    <div class="worlds">
                        <For each=move || filtered.get() key=|s| s.id.clone() children=move |first: Server| {
                            let id = first.id.clone();
                            // Follows this server's latest state; keeps the last one while it is being removed.
                            let server = Memo::new(move |previous: Option<&Server>| {
                                app.servers
                                    .with(|all| all.iter().find(|s| s.id == id).cloned())
                                    .or_else(|| previous.cloned())
                                    .unwrap_or_else(|| first.clone())
                            });
                            view! {
                                <ServerCard server=server on_open=on_open />
                            }
                        } />
                    </div>
                }.into_any(),
            }}
        </div>
    }
}
