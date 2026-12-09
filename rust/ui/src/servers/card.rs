use crate::{api, look::ServerIcon, state::{use_app, Server, Tone}};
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
    // (processor %, memory in MB)
    let usage = RwSignal::new(None::<(f64, f64)>);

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
            usage.set(None);
            return;
        }
        let update = move || {
            let Some(name) = id.try_get_value() else { return };
            spawn_local(async move {
                let used = api::reply("get_server_usage", json!({ "serverName": name })).await;
                if let (true, Some(cpu), Some(mb)) = (used["success"] == true, used["cpu"].as_f64(), used["ramMB"].as_f64()) {
                    usage.try_set(Some((cpu, mb)));
                }
                let result = api::reply("get_player_count", json!({ "serverName": name })).await;
                if result["success"] == true {
                    if let (Some(online), Some(max)) = (result["online"].as_u64(), result["max"].as_u64()) {
                        players.try_set(Some((online, max)));
                    }
                }
            });
        };
        update();
        timer.set_value(set_interval_with_handle(update, Duration::from_secs(4)).ok());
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

    let status_line = move || {
        if running.get() {
            match players.get() {
                Some((0, _)) => "Running · nobody on".to_string(),
                Some((online, _)) => format!("{online} playing"),
                None => "Running".to_string(),
            }
        } else if starting.get() {
            "Starting…".to_string()
        } else {
            "Off".to_string()
        }
    };

    view! {
        <article class=move || format!("world is-{}", server.with(|s| s.status.to_lowercase())) on:click=move |e| {
            // Buttons inside do their own thing.
            let on_button = e.target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .is_some_and(|t| t.closest("button").ok().flatten().is_some());
            if !on_button {
                open();
            }
        }>
            <button type="button" class="world-open" data-tilt="14" on:click=move |_| open()>
                <ServerIcon server=Signal::derive(move || Some(server.get())) />
                <strong>{move || server.with(|s| s.name.clone())}</strong>
            </button>
            <p class="world-status">{status_line}</p>
            <p class="world-facts">
                {move || match usage.get().filter(|_| running.get()) {
                    Some((cpu, mb)) => view! { <span><b>{format!("{cpu:.0}%")}</b>"processor"</span><span><b>{format!("{:.1} GB", mb / 1024.0)}</b>"memory"</span> }.into_any(),
                    None => view! { <span><b>{move || server.with(|s| s.version.clone())}</b>"version"</span><span><b>{ram()} " GB"</b>"memory"</span> }.into_any(),
                }}
            </p>
            <div class="world-actions">
                {move || stopped.get().then(|| view! {
                    <button type="button" class="pill is-go" disabled=move || start_pending.get() on:click=move |_| start()>
                        {move || if start_pending.get() { "Starting…" } else { "Start" }}
                    </button>
                })}
                {move || running.get().then(|| view! {
                    <button type="button" class="pill" on:click=move |_| stop()>"Stop"</button>
                    <button type="button" class="pill" disabled=move || restarting.get() on:click=move |_| restart()>
                        {move || if restarting.get() { "Restarting…" } else { "Restart" }}
                    </button>
                })}
                {move || (starting.get() || running.get()).then(|| view! {
                    <button type="button" class=move || if confirm_kill.get() { "pill is-danger" } else { "pill is-quiet" } on:click=move |_| kill()>
                        {move || if confirm_kill.get() { "Confirm force stop" } else { "Force stop" }}
                    </button>
                })}
            </div>
            {move || start_error.get().map(|error| view! {
                <div class="app-server-start-error" role="alert">
                    <strong>"Couldn’t start this server"</strong>
                    <p>{error}</p>
                </div>
            })}
        </article>
    }
}
