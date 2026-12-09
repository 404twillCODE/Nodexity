use crate::{api, parts::ToggleSwitch, state::{use_app, Tone}, updates::AboutUpdates};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};

const INPUT: &str = "w-full bg-background-secondary border border-border px-3 py-2 text-text-primary font-mono text-sm focus:outline-none focus:border-accent/50 rounded";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    General,
    Server,
    Console,
    Java,
    Dev,
    About,
}

/// JavaScript's truthiness, which the stored values have always been read with.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// The stored number, or `default` when it is missing or zero.
fn number(value: &Value, default: f64) -> f64 {
    value.as_f64().or_else(|| value.as_str().and_then(|s| s.trim().parse().ok())).filter(|n| *n != 0.0 && !n.is_nan()).unwrap_or(default)
}

/// Like `parseInt(text) || default`.
fn parse_int(text: &str, default: i64) -> i64 {
    let text = text.trim_start();
    let end = text.char_indices().find(|&(i, c)| !(c.is_ascii_digit() || (i == 0 && (c == '-' || c == '+')))).map_or(text.len(), |(i, _)| i);
    text[..end].parse().ok().filter(|n| *n != 0).unwrap_or(default)
}

#[component]
pub fn SettingsView() -> impl IntoView {
    let app = use_app();
    let tab = RwSignal::new(Tab::General);
    let max_ram = RwSignal::new(32.0_f64);
    let loading = Memo::new(move |_| app.settings.with(|s| s.is_null()));
    spawn_local(async move {
        let Ok(info) = api::call::<Value>("get_system_info", json!({})).await else { return };
        let Some(total) = info["memory"]["totalGB"].as_f64() else { return };
        // Use 80% of total as safe max, but at least 4GB.
        let max = (total * 0.8).floor().max(4.0);
        if max_ram.try_set(max).is_some() {
            return;
        }
        // The default must not exceed what this computer has.
        if app.settings.with_untracked(|s| s["defaultRAM"].as_f64().is_some_and(|ram| ram > max)) {
            app.save_settings(json!({ "defaultRAM": max as i64 }));
        }
    });
    let tab_button = move |target: Tab, label: &'static str| view! {
        <button
            on:click=move |_| tab.set(target)
            aria-pressed=move || if tab.get() == target { "true" } else { "false" }
            class=move || format!("px-4 py-2 text-sm font-mono uppercase tracking-wider transition-colors border-b-2 {}",
                if tab.get() == target { "text-accent border-accent" } else { "text-text-secondary border-transparent hover:text-text-primary" })>
            {label}
        </button>
    };
    view! {
        {move || if loading.get() {
            view! {
                <div class="h-full overflow-y-auto p-8">
                    <div class="text-text-secondary font-mono text-sm">"Loading settings..."</div>
                </div>
            }.into_any()
        } else {
            view! {
                <div class="app-page app-settings h-full overflow-y-auto p-8">
                    <div class="app-page-header fade-in">
                        <h1 class="text-3xl font-semibold text-text-primary font-mono mb-2">
                            "Settings"
                        </h1>
                    </div>

                    <div class="app-tabs flex gap-2 mb-6 border-b border-border" aria-label="Settings categories">
                        {tab_button(Tab::General, "General")}
                        {app.part_on("minecraft").then(|| tab_button(Tab::Server, "Server defaults"))}
                        {app.part_on("minecraft").then(|| tab_button(Tab::Console, "Console"))}
                        {app.part_on("minecraft").then(|| tab_button(Tab::Java, "Java"))}
                        {tab_button(Tab::Dev, "Developer")}
                        {tab_button(Tab::About, "About")}
                    </div>

                    <div class="space-y-6">
                        {move || match tab.get() {
                            Tab::General => view! { <General /> }.into_any(),
                            Tab::Server => view! { <ServerDefaults max_ram=max_ram /> }.into_any(),
                            Tab::Console => view! { <Console /> }.into_any(),
                            Tab::Java => view! {
                                <div class="system-card p-6 fade-in">
                                    <h2 class="text-lg font-semibold text-text-primary font-mono mb-2">"Java"</h2>
                                    <p class="text-sm text-text-secondary mb-4">"Different Minecraft versions need different Java. With all of these, any version can run."</p>
                                    <crate::javaget::JavaDownloads />
                                </div>
                            }.into_any(),
                            Tab::Dev => view! { <Developer /> }.into_any(),
                            Tab::About => view! { <About /> }.into_any(),
                        }}
                    </div>
                </div>
            }.into_any()
        }}
    }
}

/// A switch for one setting; `default` is what a missing value means.
#[component]
fn Setting(
    title: &'static str,
    help: &'static str,
    key: &'static str,
    #[prop(optional)] default: bool,
) -> impl IntoView {
    let app = use_app();
    let checked = Signal::derive(move || app.settings.with(|s| if default { s[key] != false } else { truthy(&s[key]) }));
    view! {
        <div class="flex items-center justify-between">
            <div>
                <span>{title}</span>
                <p class="text-xs text-text-muted">{help}</p>
            </div>
            <ToggleSwitch checked=checked
                on_change=move |on: bool| app.save_settings(json!({ key: on }))
                label=title />
        </div>
    }
}

#[component]
fn Notification(title: &'static str, help: &'static str, key: &'static str, label: &'static str) -> impl IntoView {
    let app = use_app();
    let checked = Signal::derive(move || app.settings.with(|s| s["notifications"][key] != false));
    view! {
        <div class="flex items-center justify-between">
            <div>
                <span>{title}</span>
                <p class="text-xs text-text-muted">{help}</p>
            </div>
            <ToggleSwitch checked=checked
                on_change=move |on: bool| {
                    let mut all = app.settings.with_untracked(|s| s["notifications"].as_object().cloned()).unwrap_or_default();
                    all.insert(key.to_string(), on.into());
                    app.save_settings(json!({ "notifications": all }));
                }
                label=label />
        </div>
    }
}

/// A whole-number setting. What cannot be read becomes `default`.
#[component]
fn NumberInput(
    key: &'static str,
    default: i64,
    min: &'static str,
    max: &'static str,
    #[prop(optional)] step: Option<&'static str>,
    #[prop(optional)] clamp: bool,
) -> impl IntoView {
    let app = use_app();
    let shown = move || app.settings.with(|s| number(&s[key], default as f64)).to_string();
    view! {
        <input type="number" min=min max=max step=step class=INPUT
            prop:value=shown
            on:input=move |e| {
                let input = event_target::<web_sys::HtmlInputElement>(&e);
                let mut value = parse_int(&input.value(), default);
                if clamp {
                    value = value.clamp(parse_int(min, 1), parse_int(max, 1));
                }
                if input.value().parse::<f64>() != Ok(value as f64) {
                    input.set_value(&value.to_string());
                }
                app.save_settings(json!({ key: value }));
            } />
    }
}

#[component]
fn GraphHistory() -> impl IntoView {
    let app = use_app();
    let chosen = Memo::new(move |_| app.settings.with(|s| s["graphMinutes"].as_u64()).unwrap_or(5));
    view! {
        <div class="flex items-center justify-between">
            <div>
                <span>"Graph history"</span>
                <p class="text-xs text-text-muted">"How far back the processor and memory graphs go"</p>
            </div>
            <select class="select-custom" aria-label="Graph history"
                on:change=move |e| app.save_settings(json!({ "graphMinutes": event_target_value(&e).parse::<u64>().unwrap_or(5) }))>
                {crate::detail::overview::GRAPH_MINUTES.iter().map(|&m| view! {
                    <option value=m.to_string() selected=move || chosen.get() == m>{format!("{m} min")}</option>
                }).collect_view()}
            </select>
        </div>
    }
}

#[component]
fn TourAgain() -> impl IntoView {
    view! {
        <div class="flex items-center justify-between">
            <div>
                <span>"Tour of the app"</span>
                <p class="text-xs text-text-muted">"A short walk through the parts of Nodexity"</p>
            </div>
            <button type="button" class="btn-secondary press"
                on:click=move |_| { if let Some(t) = use_context::<crate::tour::TourStart>() { t.0.set(true) } }>"Take the tour"</button>
        </div>
    }
}

#[component]
fn StartPage() -> impl IntoView {
    let app = use_app();
    let chosen = Signal::derive(move || app.settings.with(|s| s["startPage"].as_str().unwrap_or("home").to_string()));
    #[allow(unused_mut)]
    let mut options = vec![("home", "Home")];
    if app.part_on("minecraft") {
        options.push(("servers", "Minecraft servers"));
    }
    #[cfg(feature = "launcher")]
    if app.part_on("launcher") { options.push(("play", "Play Minecraft")); }
    #[cfg(feature = "ark")]
    if app.part_on("ark") { options.push(("ark", "ARK servers")); }
    view! {
        <div class="flex items-center justify-between">
            <div>
                <span>"Start page"</span>
                <p class="text-xs text-text-muted">"The screen Nodexity opens on"</p>
            </div>
            <select class="select-custom" aria-label="Start page"
                on:change=move |e| app.save_settings(json!({ "startPage": event_target_value(&e) }))>
                {options.into_iter().map(|(value, label)| view! {
                    <option value=value selected=move || chosen.get() == value>{label}</option>
                }).collect_view()}
            </select>
        </div>
    }
}

#[component]
fn General() -> impl IntoView {
    view! {
        <div class="system-card p-6 fade-in" style="animation-delay:0.1s">
            <h2 class="text-lg font-semibold text-text-primary font-mono mb-4">
                "Application"
            </h2>
            <div class="space-y-4 text-text-secondary font-mono text-sm">
                <StartPage />
                {(!crate::app::in_part_window()).then(|| view! { <TourAgain /> })}
                <Setting title="Show boot sequence" help="Display boot animation on launch" key="showBootSequence" default=true />
                <Setting title="Minimize to system tray" help="Keep app running in background" key="minimizeToTray" />
                <Setting title="Start when you sign in" help="Launch automatically on system startup" key="startWithWindows" />
                <Setting title="Check for updates automatically" help="Automatically check for app updates" key="autoUpdateCheck" default=true />
            </div>
        </div>

        <div class="system-card p-6 fade-in" style="animation-delay:0.2s">
            <h2 class="text-lg font-semibold text-text-primary font-mono mb-4">
                "Notifications"
            </h2>
            <div class="space-y-4 text-text-secondary font-mono text-sm">
                <Notification title="Server status changes" help="Notify when servers start or stop" key="statusChanges" label="Server status changes notifications" />
                <Notification title="Server crashes" help="Alert when servers crash unexpectedly" key="crashes" label="Server crashes notifications" />
                <Notification title="Update available" help="Notify when app updates are available" key="updates" label="Update available notifications" />
            </div>
        </div>

        <div class="system-card p-6 fade-in" style="animation-delay:0.3s">
            <h2 class="text-lg font-semibold text-text-primary font-mono mb-4">
                "Interface & Performance"
            </h2>
            <div class="space-y-4 text-text-secondary font-mono text-sm">
                <Setting title="Reduce animations" help="Minimize motion effects across the UI" key="reduceAnimations" />
                <Setting title="Moving background" help="The landscape shifts as you move the pointer and change pages" key="movingBackground" default=true />
                <Setting title="Fireflies" help="Little lights over the landscape while a server runs" key="fireflies" default=true />
                <GraphHistory />
                <div>
                    <label class="block mb-2 text-text-primary">"Status refresh rate (seconds)"</label>
                    <NumberInput key="statusRefreshRate" default=2 min="1" max="10" clamp=true />
                    <p class="text-xs text-text-muted mt-1">"Controls how often server status updates"</p>
                </div>
            </div>
        </div>
    }
}

#[component]
fn ServerDefaults(max_ram: RwSignal<f64>) -> impl IntoView {
    let app = use_app();
    let ram = Memo::new(move |_| app.settings.with(|s| number(&s["defaultRAM"], 4.0)));
    let backups = Memo::new(move |_| app.settings.with(|s| truthy(&s["autoBackup"])));
    let slider = NodeRef::<leptos::html::Input>::new();
    // The value is set after the maximum, or the browser would clamp it to the old one.
    Effect::new(move |_| {
        let (value, max) = (ram.get(), max_ram.get());
        if let Some(input) = slider.get() {
            input.set_max(&max.to_string());
            input.set_value(&value.to_string());
        }
    });
    // The filled part stops at the 18px thumb.
    let fill = move || {
        let part = ((ram.get() - 1.0) / (max_ram.get() - 1.0)).clamp(0.0, 1.0);
        format!("z-index:1;width:calc((100% - 18px) * {part})")
    };
    view! {
        <div class="system-card p-6 fade-in" style="animation-delay:0.1s">
            <h2 class="text-lg font-semibold text-text-primary font-mono mb-4">
                "Default Server Settings"
            </h2>
            <div class="space-y-4 text-text-secondary font-mono text-sm">
                <div>
                    <label class="block mb-2 text-text-primary">"Default RAM Allocation: "{move || ram.get()}" GB"</label>
                    <div class="flex items-center gap-4 relative">
                        <div class="flex-1 relative h-2">
                            <div class="ram-fill absolute inset-y-0 left-0 h-2 bg-accent rounded-l-lg pointer-events-none" style=fill></div>
                            <input node_ref=slider type="range" min="1" max=move || max_ram.get().to_string()
                                on:input=move |e| app.save_settings(json!({ "defaultRAM": parse_int(&event_target_value(&e), 4) }))
                                class="absolute inset-0 w-full h-2 appearance-none cursor-pointer slider-custom bg-transparent"
                                style="z-index:5" />
                        </div>
                    </div>
                    <div class="flex justify-between text-xs text-text-muted font-mono mt-1">
                        <span>"1GB"</span>
                        <span>{move || max_ram.get()}"GB"</span>
                    </div>
                    <p class="text-xs text-text-muted mt-1">"Default RAM for new servers"</p>
                </div>
                <div>
                    <label class="block mb-2 text-text-primary">"Default Port"</label>
                    <NumberInput key="defaultPort" default=25565 min="1024" max="65535" />
                    <p class="text-xs text-text-muted mt-1">"Default port for new servers (1024-65535)"</p>
                </div>
                // Shown on when never set, while the backup fields wait for a stored value.
                <Setting title="Auto-backup enabled" help="Automatically backup servers" key="autoBackup" default=true />
                {move || backups.get().then(|| view! {
                    <div class="pl-4 space-y-3 border-l-2 border-border">
                        <div>
                            <label class="block mb-2 text-text-primary">"Backup Interval (hours)"</label>
                            <NumberInput key="backupInterval" default=24 min="1" max="168" />
                        </div>
                        <div>
                            <label class="block mb-2 text-text-primary">"Maximum Backups"</label>
                            <NumberInput key="maxBackups" default=10 min="1" max="100" />
                            <p class="text-xs text-text-muted mt-1">"Old backups will be deleted when limit is reached"</p>
                        </div>
                    </div>
                })}
            </div>
        </div>
    }
}

#[component]
fn Console() -> impl IntoView {
    view! {
        <div class="system-card p-6 fade-in" style="animation-delay:0.1s">
            <h2 class="text-lg font-semibold text-text-primary font-mono mb-4">
                "Console"
            </h2>
            <div class="space-y-4 text-text-secondary font-mono text-sm">
                <Setting title="Auto scroll by default" help="Automatically scroll console to bottom" key="consoleAutoScroll" default=true />
                <div>
                    <label class="block mb-2 text-text-primary">"Max console lines"</label>
                    <NumberInput key="maxConsoleLines" default=1000 min="100" max="10000" step="100" />
                    <p class="text-xs text-text-muted mt-1">"Maximum lines to keep in console (100-10000)"</p>
                </div>
                <Setting title="Show timestamps" help="Display timestamps in console output" key="showTimestamps" default=true />
                <Setting title="Word wrap" help="Wrap long lines in console" key="consoleWordWrap" />
                <div>
                    <label class="block mb-2 text-text-primary">"Font size"</label>
                    <NumberInput key="consoleFontSize" default=12 min="10" max="20" />
                    <p class="text-xs text-text-muted mt-1">"Console font size in pixels (10-20)"</p>
                </div>
            </div>
        </div>
    }
}

#[component]
fn Developer() -> impl IntoView {
    let app = use_app();
    let dev_mode = Memo::new(move |_| app.settings.with(|s| truthy(&s["devMode"])));
    // The web view's own confirm box does not work under Tauri, so ask with a second click.
    let confirm_reset = RwSignal::new(false);
    let reset = move |_| {
        if !confirm_reset.get_untracked() {
            confirm_reset.set(true);
            return;
        }
        spawn_local(async move {
            if api::call::<Value>("reset_setup", json!({})).await.is_ok() {
                let _ = window().location().reload();
            } else {
                app.notify(Tone::Error, "Reset failed", "Failed to reset setup. Please try again.");
            }
        });
    };
    let config_file = move || {
        app.settings.with(|s| match s["serversDirectory"].as_str().filter(|d| !d.is_empty()) {
            Some(dir) => {
                let slash = if dir.contains('\\') { '\\' } else { '/' };
                let folder = dir.strip_suffix("servers").and_then(|d| d.strip_suffix(slash)).unwrap_or(dir);
                format!("{folder}{slash}servers.json")
            }
            None => "servers.json".to_string(),
        })
    };
    view! {
        <div class="system-card p-6 border-yellow-500/20 fade-in" style="animation-delay:0.1s">
            <h2 class="text-lg font-semibold text-text-primary font-mono mb-4">
                "Developer Mode"
            </h2>
            <div class="space-y-4 text-text-secondary font-mono text-sm">
                <div class="flex items-center justify-between">
                    <div>
                        <span>"Enable developer mode"</span>
                        <p class="text-xs text-text-muted">"Show advanced developer options"</p>
                    </div>
                    <ToggleSwitch checked=dev_mode
                        on_change=move |on: bool| app.save_settings(json!({ "devMode": on }))
                        label="Enable developer mode" />
                </div>
                {move || dev_mode.get().then(|| view! {
                    <div class="pl-4 space-y-4 border-l-2 border-yellow-500/30 mt-4">
                        <div>
                            <p class="text-text-secondary font-mono text-sm mb-2">
                                "Reset first time setup to show the setup screen again on next launch."
                            </p>
                            <button on:click=reset class="btn-secondary press">
                                {move || if confirm_reset.get() { "Confirm reset setup" } else { "Reset setup" }}
                            </button>
                        </div>
                        <div>
                            <label class="block mb-2 text-text-primary">"Config file location"</label>
                            <input type="text" prop:value=config_file readonly=true
                                class="w-full bg-background-secondary border border-border px-3 py-2 text-text-primary font-mono text-xs focus:outline-none focus:border-accent/50 rounded" />
                            <p class="text-xs text-text-muted mt-1">"Location of the configuration file"</p>
                        </div>
                    </div>
                })}
            </div>
        </div>
    }
}

#[component]
fn About() -> impl IntoView {
    view! {
        <div class="system-card p-6 fade-in" style="animation-delay:0.1s">
            <h2 class="text-lg font-semibold text-text-primary font-mono mb-4">
                "About Nodexity"
            </h2>
            <p class="text-sm text-text-secondary font-mono mb-4">
                {concat!("Nodexity is a local first Minecraft server manager. Version ", env!("CARGO_PKG_VERSION"), ".")}
            </p>
            <AboutUpdates />
            <div class="about-links">
                <a class="btn-secondary" href="https://discord.gg/rFJeUQ6CbE">"Join our Discord"</a>
                <a class="btn-secondary" href="https://nodexity.com/donate">"Donate"</a>
                <a class="btn-secondary" href="https://modrinth.com">"Modrinth"</a>
            </div>
            <h3 class="text-sm font-semibold text-text-primary font-mono uppercase tracking-wider mb-3">
                "Third-party licenses"
            </h3>
            <p class="text-xs text-text-muted font-mono mb-4">
                "This app uses the following open source software. See each project for full license text."
            </p>
            <div class="space-y-4 text-sm font-mono">
                <div class="border border-border rounded-lg p-4 bg-background-secondary">
                    <div class="font-semibold text-text-primary mb-1">"Modrinth"</div>
                    <p class="text-text-secondary text-xs mb-2">
                        "Plugin discovery and installation uses the Modrinth API."
                    </p>
                    <a href="https://modrinth.com" target="_blank" rel="noopener noreferrer" class="text-accent hover:underline text-xs">
                        "modrinth.com"
                    </a>
                </div>
            </div>
        </div>
    }
}
