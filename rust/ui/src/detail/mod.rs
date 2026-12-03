//! One server's screen: header, tabs and their contents.
mod advanced;
mod console;
mod code;
mod typing;
mod console_utils;
mod files;
mod mods;
mod nbt;
mod overview;
mod plugins;
mod properties;
mod worlds;

use crate::{api, parts::StatusBadge, state::{use_app, Server, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};
use std::time::Duration;
use wasm_bindgen::{JsCast, JsValue};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Tab {
    Dashboard,
    Console,
    Files,
    Plugins,
    Mods,
    Worlds,
    Properties,
    Settings,
}

const TABS: [(Tab, &str); 8] = [
    (Tab::Dashboard, "Overview"),
    (Tab::Console, "Console"),
    (Tab::Files, "Files"),
    (Tab::Plugins, "Plugins"),
    (Tab::Mods, "Mods"),
    (Tab::Worlds, "Worlds"),
    (Tab::Properties, "Game settings"),
    (Tab::Settings, "Advanced"),
];

/// An hour of samples at one per second.
const HISTORY: usize = 3600;

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Usage {
    cpu: f64,
    ram: f64,
    ram_mb: f64,
}

/// What the tabs share. It lives as long as the screen, so switching tabs keeps it.
#[derive(Clone, Copy)]
pub(crate) struct Detail {
    name: StoredValue<String>,
    server: Memo<Option<Server>>,
    running: Memo<bool>,
    tab: RwSignal<Tab>,
    console: console::Console,
    usage: RwSignal<Option<Usage>>,
    /// (time, processor, memory in MB)
    usage_history: RwSignal<Vec<(f64, f64, f64)>>,
    /// (online, most allowed)
    players: RwSignal<Option<(f64, f64)>>,
    /// (time, players online)
    player_history: RwSignal<Vec<(f64, f64)>>,
    local_address: RwSignal<Option<String>>,
    range: RwSignal<usize>,
    ram: RwSignal<f64>,
    saving_ram: RwSignal<bool>,
    confirm_delete: RwSignal<bool>,
}

impl Detail {
    fn with_server<T: Default>(&self, f: impl FnOnce(&Server) -> T) -> T {
        self.server.with(|s| s.as_ref().map(f).unwrap_or_default())
    }

    fn server_name(&self) -> String {
        self.with_server(|s| s.name.clone())
    }
}

/// True if the text reached the clipboard.
pub(crate) async fn copy_text(text: &str) -> bool {
    let write = || {
        let clipboard = js_sys::Reflect::get(window().navigator().as_ref(), &"clipboard".into()).ok()?;
        let function: js_sys::Function = js_sys::Reflect::get(&clipboard, &"writeText".into()).ok()?.dyn_into().ok()?;
        function.call1(&clipboard, &JsValue::from_str(text)).ok()?.dyn_into::<js_sys::Promise>().ok()
    };
    match write() {
        Some(promise) => wasm_bindgen_futures::JsFuture::from(promise).await.is_ok(),
        None => false,
    }
}

fn push_capped<T>(all: &mut Vec<T>, item: T) {
    all.push(item);
    let extra = all.len().saturating_sub(HISTORY);
    all.drain(..extra);
}

type Timer = StoredValue<Option<IntervalHandle>, LocalStorage>;

fn stop(timer: Timer) {
    if let Some(Some(handle)) = timer.try_get_value() {
        handle.clear();
    }
}

/// Runs `load` now and then repeatedly, until the next call with the same `timer` or until cleanup.
fn poll(timer: Timer, every: u64, load: impl Fn() + Clone + 'static) {
    stop(timer);
    load();
    timer.set_value(set_interval_with_handle(load, Duration::from_millis(every)).ok());
}

fn poll_timer() -> Timer {
    let timer = StoredValue::new_local(None::<IntervalHandle>);
    on_cleanup(move || stop(timer));
    timer
}

fn watch_activity(d: Detail) {
    // A new run starts new graphs.
    Effect::new(move |_| {
        d.running.track();
        d.usage_history.set(Vec::new());
        d.player_history.set(Vec::new());
    });

    let usage_timer = poll_timer();
    Effect::new(move |_| {
        if !d.running.get() {
            stop(usage_timer);
            d.usage.set(None);
            return;
        }
        poll(usage_timer, 2500, move || spawn_local(async move {
            let Some(server_name) = d.name.try_get_value() else { return };
            let result = api::reply("get_server_usage", json!({ "serverName": server_name })).await;
            let (Some(cpu), Some(ram_mb)) = (result["cpu"].as_f64(), result["ramMB"].as_f64()) else { return };
            if result["success"] != true || d.running.try_get_untracked() != Some(true) {
                return;
            }
            let ram = result["ram"].as_f64().filter(|r| *r != 0.0).unwrap_or(ram_mb / 1024.0);
            d.usage.try_set(Some(Usage { cpu, ram, ram_mb }));
            d.usage_history.try_update(|h| push_capped(h, (js_sys::Date::now(), cpu, ram_mb)));
        }));
    });

    let info_timer = poll_timer();
    let round = StoredValue::new(0u32);
    Effect::new(move |_| {
        let running = d.running.get();
        // Replies asked for before the server changed state are ignored.
        round.update_value(|r| *r += 1);
        let this = round.get_value();
        poll(info_timer, 5000, move || spawn_local(async move {
            let Some(server_name) = d.name.try_get_value() else { return };
            let info = api::call::<Value>("get_system_info", json!({})).await;
            let players = if running {
                Some(api::reply("get_player_count", json!({ "serverName": server_name })).await)
            } else {
                None
            };
            if round.try_get_value() != Some(this) {
                return;
            }
            let address = info.ok().and_then(|i| i["localAddress"].as_str().filter(|a| !a.is_empty()).map(str::to_string));
            if d.local_address.try_get_untracked().is_some_and(|old| old != address) {
                d.local_address.set(address);
            }
            match players {
                Some(p) if p["success"] == true && p["online"].is_number() => {
                    let online = p["online"].as_f64().unwrap_or(0.0);
                    d.players.try_set(Some((online, p["max"].as_f64().unwrap_or(0.0))));
                    d.player_history.try_update(|h| push_capped(h, (js_sys::Date::now(), online)));
                }
                Some(_) => {}
                None => {
                    d.players.try_set(None);
                }
            }
        }));
    });
}

#[component]
fn Header(d: Detail, on_back: Callback<()>) -> impl IntoView {
    let app = use_app();
    let starting_request = RwSignal::new(false);
    let restarting = RwSignal::new(false);
    let confirm_kill = RwSignal::new(false);
    let status = Memo::new(move |_| d.with_server(|s| s.status.clone()));
    let ram = move || d.with_server(|s| s.ram_gb).filter(|g| *g > 0.0);
    let ram_to_use = move || d.server.with_untracked(|s| s.as_ref().and_then(|s| s.ram_gb)).filter(|g| *g > 0.0).unwrap_or(4.0);

    let run = move |command: &'static str, ram_gb: Option<f64>, title: &'static str, fallback: &'static str, done: Option<RwSignal<bool>>| {
        let server_name = d.name.get_value();
        spawn_local(async move {
            let result = app.server_action(command, server_name, ram_gb).await;
            if result["success"] != true {
                app.notify(Tone::Error, title, result["error"].as_str().filter(|e| !e.is_empty()).unwrap_or(fallback));
            }
            if let Some(flag) = done {
                flag.try_set(false);
            }
        });
    };
    let start = move |_| {
        if starting_request.get_untracked() {
            return;
        }
        starting_request.set(true);
        run("start_server", Some(ram_to_use()), "Start failed", "Unable to start the server.", Some(starting_request));
    };
    let stop = move |_| run("stop_server", None, "Stop failed", "Unable to stop the server.", None);
    let restart = move |_| {
        restarting.set(true);
        run("restart_server", Some(ram_to_use()), "Restart failed", "Unable to restart the server.", Some(restarting));
    };
    let kill = move |_| {
        if !confirm_kill.get_untracked() {
            confirm_kill.set(true);
            return;
        }
        run("kill_server", None, "Kill failed", "Unable to kill the server.", Some(confirm_kill));
    };
    let kill_button = move || view! {
        <button on:click=kill class=move || if confirm_kill.get() {
            "bg-red-500 hover:bg-red-600 px-4 py-2 rounded font-mono text-sm uppercase tracking-wider transition-colors press"
        } else {
            "btn-secondary press"
        }>
            {move || if confirm_kill.get() { "Confirm force stop" } else { "Force stop" }}
        </button>
    };

    let copy_lan = move |address: String| {
        spawn_local(async move {
            copy_text(&address).await;
        });
        app.notify(Tone::Success, "Copied", "LAN address copied to clipboard.");
    };

    view! {
        <div class="border-b border-border bg-background-secondary p-4 sm:p-6 min-w-0">
            <div class="flex items-center justify-between gap-4 flex-wrap sm:flex-nowrap">
                <div class="flex items-center gap-3 sm:gap-4 min-w-0 flex-1">
                    <button on:click=move |_| on_back.run(()) class="text-text-secondary hover:text-text-primary font-mono text-sm transition-colors flex-shrink-0">"← BACK"</button>
                    <div class="h-6 w-px bg-border flex-shrink-0 hidden sm:block"></div>
                    <div class="min-w-0 flex-1">
                        <h1 class="text-xl sm:text-2xl font-semibold text-text-primary font-mono mb-1 truncate">{move || d.server_name()}</h1>
                        <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs sm:text-sm text-text-secondary font-mono">
                            <StatusBadge status=status />
                            <span class="whitespace-nowrap">"Version: "{move || d.with_server(|s| s.version.clone())}</span>
                            <span class="whitespace-nowrap">"Port: "{move || d.with_server(|s| s.port)}</span>
                            {move || ram().map(|gb| view! { <span class="whitespace-nowrap">{format!("RAM: {gb}GB")}</span> })}
                            {move || d.local_address.get().map(|address| {
                                let full = move || format!("{address}:{}", d.with_server(|s| s.port));
                                let shown = full.clone();
                                view! {
                                    <span class="text-accent flex-shrink-0">"•"</span>
                                    <button type="button" on:click=move |_| copy_lan(full()) title="Click to copy"
                                        class="whitespace-nowrap text-xs sm:text-sm font-mono px-2 py-1 rounded border border-accent/40 text-accent bg-accent/5 hover:bg-accent/10 hover:border-accent/60 transition-colors">
                                        {shown}
                                    </button>
                                }
                            })}
                            {move || d.usage.get().filter(|_| d.running.get()).map(|usage| view! {
                                <span class="text-accent flex-shrink-0">"•"</span>
                                <span class="whitespace-nowrap">{format!("CPU: {:.1}%", usage.cpu)}</span>
                                <span class="whitespace-nowrap">{format!("RAM: {:.0} MB", usage.ram_mb)}</span>
                            })}
                        </div>
                    </div>
                </div>
                <div class="flex items-center gap-2 flex-shrink-0 w-full sm:w-auto justify-end sm:justify-start">
                    {move || match status.get().as_str() {
                        "STOPPED" => view! {
                            <button on:click=start disabled=move || starting_request.get() class="btn-primary press">
                                {move || if starting_request.get() { "Starting…" } else { "Start server" }}
                            </button>
                        }.into_any(),
                        "RUNNING" => view! {
                            <button on:click=stop class="btn-secondary press">"STOP"</button>
                            <button on:click=restart disabled=move || restarting.get() class="btn-secondary disabled:opacity-50 disabled:cursor-not-allowed"
                                class:press=move || !restarting.get()>
                                {move || if restarting.get() { "RESTARTING..." } else { "RESTART" }}
                            </button>
                            {kill_button()}
                        }.into_any(),
                        "STARTING" => view! {
                            <div class="text-sm text-yellow-400 font-mono uppercase tracking-wider px-4 py-2">"Starting..."</div>
                            {kill_button()}
                        }.into_any(),
                        _ => ().into_any(),
                    }}
                </div>
            </div>
        </div>
    }
}

#[component]
fn Screen(d: Detail, on_back: Callback<()>) -> impl IntoView {
    let supports_plugins = RwSignal::new(None::<bool>);
    let supports_mods = RwSignal::new(None::<bool>);
    // Checked again on every tab change: the server's jar can be replaced from the Files tab.
    Effect::new(move |_| {
        d.tab.track();
        for (command, key, hidden, support) in [
            ("check_jar_supports_plugins", "supportsPlugins", Tab::Plugins, supports_plugins),
            ("check_jar_supports_mods", "supportsMods", Tab::Mods, supports_mods),
        ] {
            let server_name = d.name.get_value();
            spawn_local(async move {
                let result = api::reply(command, json!({ "serverName": server_name })).await;
                let supports = result[key].as_bool().unwrap_or(false);
                if support.try_get_untracked().is_some_and(|old| old != Some(supports)) {
                    support.set(Some(supports));
                }
                if !supports && d.tab.try_get_untracked() == Some(hidden) {
                    d.tab.set(Tab::Console);
                }
            });
        }
    });

    view! {
        <div class="app-server-detail h-full min-h-0 flex flex-col overflow-hidden bg-background">
            <Header d=d on_back=on_back />
            <div class="flex gap-2 px-4 sm:px-6 pt-3 sm:pt-4 border-b border-border bg-background-secondary overflow-x-auto min-w-0 shrink-0">
                {move || TABS.into_iter()
                    .filter(|(tab, _)| !(*tab == Tab::Plugins && supports_plugins.get() == Some(false)
                        || *tab == Tab::Mods && supports_mods.get() == Some(false)))
                    .map(|(tab, label)| view! {
                        <button aria-pressed=move || (d.tab.get() == tab).to_string() on:click=move |_| d.tab.set(tab)
                            class=move || format!("px-4 py-2 text-sm font-mono uppercase tracking-wider transition-colors border-b-2 whitespace-nowrap {}",
                                if d.tab.get() == tab { "text-accent border-accent" } else { "text-text-secondary border-transparent hover:text-text-primary" })>
                            {label}
                        </button>
                    })
                    .collect_view()}
            </div>
            <div class="flex-1 min-h-0 overflow-hidden min-w-0 flex flex-col">
                {move || {
                    let tab = d.tab.get();
                    let server_name = d.name.get_value();
                    match tab {
                        Tab::Dashboard => view! { <overview::Overview d=d /> }.into_any(),
                        Tab::Console => view! { <console::ConsoleTab d=d /> }.into_any(),
                        Tab::Settings => view! { <advanced::Advanced d=d on_back=on_back /> }.into_any(),
                        Tab::Files => view! { <files::FileEditor server_name=server_name /> }.into_any(),
                        Tab::Plugins => view! { <plugins::PluginManager server_name=server_name /> }.into_any(),
                        Tab::Mods => view! { <mods::ModManager server_name=server_name /> }.into_any(),
                        Tab::Worlds => view! { <worlds::WorldManager server_name=server_name /> }.into_any(),
                        Tab::Properties => {
                            let version = d.server.with_untracked(|s| s.as_ref().map(|s| s.version.clone()).unwrap_or_default());
                            view! { <properties::ServerPropertiesEditor server_name=server_name version=version /> }.into_any()
                        }
                    }
                }}
            </div>
        </div>
    }
}

#[component]
pub fn ServerDetail(server_name: String, on_back: Callback<()>) -> impl IntoView {
    let app = use_app();
    let name = StoredValue::new(server_name);
    let server = Memo::new(move |_| name.with_value(|n| app.servers.with(|all| all.iter().find(|s| s.id == *n).cloned())));
    let tab = RwSignal::new(Tab::Dashboard);
    let d = Detail {
        name,
        server,
        running: Memo::new(move |_| server.with(|s| s.as_ref().is_some_and(|s| s.status == "RUNNING"))),
        tab,
        console: console::use_console(name, tab),
        usage: RwSignal::new(None),
        usage_history: RwSignal::new(Vec::new()),
        players: RwSignal::new(None),
        player_history: RwSignal::new(Vec::new()),
        local_address: RwSignal::new(None),
        range: RwSignal::new(0),
        ram: RwSignal::new(4.0),
        saving_ram: RwSignal::new(false),
        confirm_delete: RwSignal::new(false),
    };
    let allocated = Memo::new(move |_| d.with_server(|s| s.ram_gb));
    Effect::new(move |_| d.ram.set(allocated.get().unwrap_or(4.0)));
    watch_activity(d);

    let loaded = Memo::new(move |_| app.servers_loaded.get());
    let found = Memo::new(move |_| server.with(Option::is_some));
    view! {
        {move || if !loaded.get() {
            view! {
                <div class="h-full flex items-center justify-center bg-background">
                    <div class="text-text-muted font-mono">"Loading server..."</div>
                </div>
            }.into_any()
        } else if !found.get() {
            view! {
                <div class="h-full flex items-center justify-center bg-background">
                    <div class="text-center">
                        <div class="text-text-muted font-mono mb-4">"Server not found: "{name.get_value()}</div>
                        <button on:click=move |_| on_back.run(())
                            class="text-accent hover:text-accent/80 font-mono text-sm transition-colors px-4 py-2 border border-accent/30 rounded hover:bg-accent/10 press">
                            "← Back to Servers"
                        </button>
                    </div>
                </div>
            }.into_any()
        } else {
            view! { <Screen d=d on_back=on_back /> }.into_any()
        }}
    }
}
