use crate::{api, parts::StatusBadge, state::{use_app, Server, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};
use std::time::Duration;
use wasm_bindgen::JsCast;

#[component]
pub fn ServerCard(server: Memo<Server>, on_open: Callback<String>) -> impl IntoView {
    let app = use_app();
    let id = StoredValue::new(server.with_untracked(|s| s.id.clone()));
    let players = RwSignal::new(None::<(u64, u64)>);
    let restarting = RwSignal::new(false);
    let confirm_kill = RwSignal::new(false);
    let start_pending = RwSignal::new(false);

    let running = Memo::new(move |_| server.with(|s| s.status == "RUNNING"));
    let stopped = Memo::new(move |_| server.with(|s| s.status == "STOPPED"));
    let starting = Memo::new(move |_| server.with(|s| s.status == "STARTING"));
    let start_error = Memo::new(move |_| server.with(|s| {
        if s.status == "STOPPED" { s.last_start_error.clone().filter(|e| !e.is_empty()) } else { None }
    }));

    let open = move || on_open.run(id.get_value());
    let ram = move || server.with_untracked(|s| s.ram_gb.filter(|r| *r > 0.0).unwrap_or(4.0));

    // Player count, while running.
    let timer = StoredValue::new(None::<IntervalHandle>);
    let clear = move || {
        if let Some(Some(old)) = timer.try_get_value() {
            old.clear();
        }
    };
    Effect::new(move |_| {
        clear();
        if !running.get() {
            players.set(None);
            return;
        }
        let update = move || {
            let Some(name) = id.try_get_value() else { return };
            spawn_local(async move {
                let result = api::reply("get_player_count", json!({ "serverName": name })).await;
                if result["success"] == true {
                    if let (Some(online), Some(max)) = (result["online"].as_u64(), result["max"].as_u64()) {
                        players.try_set(Some((online, max)));
                    }
                }
            });
        };
        update();
        timer.set_value(set_interval_with_handle(update, Duration::from_secs(8)).ok());
    });
    on_cleanup(clear);

    let failed = move |result: &Value, title: &str, fallback: &str| {
        if result["success"] != true {
            let message = result["error"].as_str().filter(|e| !e.is_empty()).unwrap_or(fallback).to_string();
            app.notify(Tone::Error, title, message);
        }
    };
    let start = move || {
        start_pending.set(true);
        let (name, ram) = (id.get_value(), ram());
        spawn_local(async move {
            let result = app.server_action("start_server", name, Some(ram)).await;
            failed(&result, "Start failed", "Unable to start the server.");
            start_pending.try_set(false);
        });
    };
    let stop = move || {
        let name = id.get_value();
        spawn_local(async move {
            let result = app.server_action("stop_server", name, None).await;
            failed(&result, "Stop failed", "Unable to stop the server.");
        });
    };
    let restart = move || {
        restarting.set(true);
        let (name, ram) = (id.get_value(), ram());
        spawn_local(async move {
            let result = app.server_action("restart_server", name, Some(ram)).await;
            failed(&result, "Restart failed", "Unable to restart the server.");
            restarting.try_set(false);
        });
    };
    let kill = move || {
        if !confirm_kill.get_untracked() {
            confirm_kill.set(true);
            return;
        }
        let name = id.get_value();
        spawn_local(async move {
            let result = app.server_action("kill_server", name, None).await;
            failed(&result, "Kill failed", "Unable to kill the server.");
            confirm_kill.try_set(false);
        });
    };

    view! {
        <article class="app-server-card fade-in" on:click=move |e| {
            // Buttons inside the card do their own thing.
            let on_button = e.target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .is_some_and(|t| t.closest("button").ok().flatten().is_some());
            if !on_button {
                open();
            }
        }>
            <div class="app-server-card-top">
                <div class="app-server-identity">
                    <span class="app-server-glyph" aria-hidden="true">
                        <svg width="25" height="25" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.3">
                            <rect x="3" y="3" width="18" height="8" rx="2" />
                            <rect x="3" y="13" width="18" height="8" rx="2" />
                            <path d="M7 7h.01M7 17h.01M11 7h6M11 17h6" />
                        </svg>
                    </span>
                    <div>
                        <button type="button" class="app-server-name" on:click=move |_| open()>{move || server.with(|s| s.name.clone())}</button>
                        <p>"Minecraft Java server"</p>
                    </div>
                </div>
                <StatusBadge status=Signal::derive(move || server.with(|s| s.status.clone())) />
            </div>
            <div class="app-server-metadata">
                <span><small>"VERSION"</small>{move || server.with(|s| s.version.clone())}</span>
                <span><small>"PORT"</small>{move || server.with(|s| s.port)}</span>
                <span><small>"MEMORY"</small>{move || server.with(|s| s.ram_gb.filter(|r| *r > 0.0).unwrap_or(4.0))} " GB"</span>
                {move || players.get().filter(|_| running.get()).map(|(online, max)| view! {
                    <span><small>"PLAYERS"</small>{online} " / " {max}</span>
                })}
            </div>
            {move || start_error.get().map(|error| view! {
                <div class="app-server-start-error" role="alert">
                    <strong>"Couldn’t start this server"</strong>
                    <p>{error}</p>
                    <button type="button" on:click=move |_| open()>"Open server details →"</button>
                </div>
            })}
            <div class="app-server-card-footer">
                <button class="app-manage-server" type="button" on:click=move |_| open()>"Manage server " <span aria-hidden="true">"↗"</span></button>
                <div class="app-server-actions">
                    {move || stopped.get().then(|| view! {
                        <button type="button" class="btn-primary" disabled=move || start_pending.get() on:click=move |e| { e.stop_propagation(); start(); }>
                            <span aria-hidden="true">"▷"</span> " " {move || if start_pending.get() { "Starting…" } else { "Start server" }}
                        </button>
                    })}
                    {move || running.get().then(|| view! {
                        <button type="button" class="btn-secondary" on:click=move |e| { e.stop_propagation(); stop(); }>"Stop"</button>
                        <button type="button" class="btn-secondary" disabled=move || restarting.get() on:click=move |e| { e.stop_propagation(); restart(); }>
                            {move || if restarting.get() { "Restarting…" } else { "Restart" }}
                        </button>
                    })}
                    {move || starting.get().then(|| view! { <span class="app-server-starting"><i></i>"Starting server…"</span> })}
                    {move || (running.get() || starting.get()).then(|| view! {
                        <button type="button" class=move || if confirm_kill.get() { "app-danger-button" } else { "app-force-stop" }
                            on:click=move |e| { e.stop_propagation(); kill(); }>
                            {move || if confirm_kill.get() { "Confirm force stop" } else { "Force stop" }}
                        </button>
                    })}
                </div>
            </div>
        </article>
    }
}
