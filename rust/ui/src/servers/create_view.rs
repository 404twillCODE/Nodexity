//! Markup of the create / import dialog.
use crate::javafit;
use super::create::{Dialog, Preset};
use crate::setup::SetupProgress;
use leptos::{portal::Portal, prelude::*};

const STEP_LABELS: [&str; 3] = ["Server Type", "Version", "Settings"];

#[derive(Clone, Copy)]
struct Kind {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    selected: &'static str,
    icon: &'static str,
    category: &'static str,
}

const fn kind(id: &'static str, name: &'static str, description: &'static str, selected: &'static str, icon: &'static str, category: &'static str) -> Kind {
    Kind { id, name, description, selected, icon, category }
}

const KINDS: [Kind; 10] = [
    kind("paper", "Paper", "High performance with plugin support", "border-green-500/50 bg-gradient-to-br from-green-500/20 to-emerald-500/20", "📄", "server"),
    kind("vanilla", "Vanilla", "Official Minecraft server", "border-blue-500/50 bg-gradient-to-br from-blue-500/20 to-cyan-500/20", "⚡", "server"),
    kind("fabric", "Fabric", "Mod support with Fabric API", "border-purple-500/50 bg-gradient-to-br from-purple-500/20 to-pink-500/20", "🧵", "server"),
    kind("purpur", "Purpur", "Paper fork with better performance", "border-pink-500/50 bg-gradient-to-br from-pink-500/20 to-rose-500/20", "🟣", "server"),
    kind("forge", "Forge", "Mod support with Forge", "border-red-500/50 bg-gradient-to-br from-red-500/20 to-rose-500/20", "🔥", "server"),
    kind("spigot", "Spigot", "Plugin support, older alternative", "border-yellow-500/50 bg-gradient-to-br from-yellow-500/20 to-orange-500/20", "🔧", "server"),
    kind("velocity", "Velocity", "Modern proxy server", "border-indigo-500/50 bg-gradient-to-br from-indigo-500/20 to-blue-500/20", "🚀", "proxy"),
    kind("waterfall", "Waterfall", "BungeeCord fork proxy", "border-teal-500/50 bg-gradient-to-br from-teal-500/20 to-cyan-500/20", "💧", "proxy"),
    kind("bungeecord", "BungeeCord", "Original proxy server", "border-amber-500/50 bg-gradient-to-br from-amber-500/20 to-yellow-500/20", "🌊", "proxy"),
    kind("manual", "Manual", "Use your own JAR", "border-gray-500/50 bg-gradient-to-br from-gray-500/20 to-slate-500/20", "📁", "manual"),
];

const INPUT: &str = "w-full bg-background-secondary border border-border px-4 py-3 text-text-primary font-mono text-sm rounded focus:outline-none focus:border-accent/50";
const CHECK: &str = "M16.707 5.293a1 1 0 010 1.414l-8 8a1 1 0 01-1.414 0l-4-4a1 1 0 011.414-1.414L8 12.586l7.293-7.293a1 1 0 011.414 0z";
const OTHER_CARD: &str = "relative p-4 rounded-lg border-2 border-border bg-background-secondary hover:border-border/80 transition-all text-left h-full flex flex-col disabled:opacity-50 disabled:cursor-not-allowed";
const SECTION: &str = "text-xs text-text-muted font-mono mb-2 uppercase tracking-wider";

fn check(class: &'static str) -> impl IntoView {
    view! {
        <svg class=class fill="currentColor" viewBox="0 0 20 20">
            <path fill-rule="evenodd" d=CHECK clip-rule="evenodd" />
        </svg>
    }
}

/// On `<body>`, outside the page and its animations.
pub fn modal(d: Dialog) -> impl IntoView {
    view! { <Portal><Modal d=d /></Portal> }
}

#[component]
fn Modal(d: Dialog) -> impl IntoView {
    let creating = Memo::new(move |_| d.creating.get());
    let step = Memo::new(move |_| d.step.get());
    let import = Memo::new(move |_| d.import_flow.get());
    let preset_flow = Memo::new(move |_| d.preset_flow.get());
    let preset = Memo::new(move |_| preset_flow.get() && !import.get());
    let manual = Memo::new(move |_| d.kind.get() == "manual");
    let single = move || preset.get() || import.get();

    view! {
        <div class="nodexity-app app-modal-layer fixed inset-0 flex items-center justify-center z-50 p-8" style="pointer-events: auto"
            class:reduce-motion=move || d.app.setting_bool("reduceAnimations", false)>
            <div class="absolute inset-0 bg-background/80 backdrop-blur-sm" on:click=move |_| d.cancel()></div>
            <div class="system-card p-6 w-full max-w-[800px] relative z-10 max-h-[90vh] overflow-y-auto custom-scrollbar pop-in" style="pointer-events: auto">
                {move || creating.get().then(|| view! {
                    <div class="app-create-progress absolute inset-0 z-20 bg-background/70 backdrop-blur-sm flex items-center justify-center">
                        <SetupProgress status=d.status title="Preparing your next world" />
                    </div>
                })}
                <h3 class="text-lg font-semibold text-text-primary font-mono">"Create server"</h3>
                <div class="flex items-center justify-between text-xs text-text-muted font-mono mt-2 mb-6">
                    <span>"Step " {move || if single() { 1 } else { step.get() + 1 }} " of " {move || if single() { 1 } else { 3 }}</span>
                    <span class="text-text-primary">
                        {move || if preset.get() { "Preset" } else if import.get() { "Import" } else { STEP_LABELS[usize::from(step.get()).min(2)] }}
                    </span>
                </div>

                <div class="space-y-6 relative z-10">
                    {move || (step.get() == 0 && !creating.get()).then(|| view! {
                        <div class="create-flow-picker" aria-label="Server setup method">
                            {[("Easy setup", true, false), ("Custom setup", false, false), ("Import a server", false, true)].map(|(label, is_preset, imported)| view! {
                                <button type="button"
                                    aria-pressed=move || (preset_flow.get() == is_preset && import.get() == imported).to_string()
                                    on:click=move |_| {
                                        d.preset_flow.set(is_preset);
                                        d.import_flow.set(imported);
                                        d.error.set(None);
                                        d.preset_error.set(None);
                                    }>{label}</button>
                            }).collect_view()}
                        </div>
                    })}
                    {move || messages(d)}
                    {move || d.port_message.get().filter(|_| step.get() == 2 && d.error.with(Option::is_none)).map(|message| view! {
                        <div class="p-3 rounded-lg border border-accent/30 bg-accent/10 text-text-secondary">
                            <div class="flex items-start gap-3">
                                <span class="text-accent text-base">"ⓘ"</span>
                                <div class="flex-1">
                                    <div class="text-xs font-mono uppercase tracking-wider text-text-muted mb-1">"Port Update"</div>
                                    <div class="font-mono text-sm text-text-primary">{message}</div>
                                </div>
                            </div>
                        </div>
                    })}

                    {move || (step.get() == 0 && import.get()).then(|| import_step(d))}
                    {move || (step.get() == 0 && preset.get()).then(|| preset_step(d))}
                    {move || (step.get() == 0 && !import.get() && !preset_flow.get()).then(|| type_step(d))}
                    {move || (step.get() == 1 && manual.get()).then(|| jar_step(d))}
                    {move || (step.get() == 1 && !manual.get()).then(|| version_step(d))}
                    {move || (step.get() == 2).then(|| settings_step(d))}
                </div>

                {footer(d)}
            </div>
        </div>
    }
}

/// The warning or error box.
fn messages(d: Dialog) -> Option<impl IntoView> {
    let (warning, error, preset_error) = (d.warning.get(), d.error.get(), d.preset_error.get());
    let shown = error.clone().or_else(|| preset_error.clone()).or_else(|| warning.clone())?;
    let bad = error.is_some() || preset_error.is_some();
    let forge = error.as_deref().is_some_and(|e| {
        let e = e.to_lowercase();
        e.contains("forge") || e.contains("files.minecraftforge.net")
    });
    let link = match d.kind.get() {
        "spigot" => Some(("https://www.spigotmc.org/wiki/buildtools/", "BuildTools", "BuildTools required for newer versions.")),
        "forge" => Some(("https://files.minecraftforge.net/", "Forge Installer", "Forge installer may be required.")),
        "bungeecord" => Some(("https://www.spigotmc.org/wiki/bungeecord/", "BungeeCord", "Manual download may be required.")),
        _ => None,
    };
    Some(view! {
        <div class=format!("p-4 rounded-lg border {}", if bad { "border-red-500/40 bg-red-500/10 text-red-200" } else { "border-yellow-500/40 bg-yellow-500/10 text-yellow-200" })>
            <div class="flex items-start gap-3">
                <span class="text-base mt-0.5">{if bad { "⚠" } else { "i" }}</span>
                <div class="flex-1">
                    <div class="font-mono text-xs uppercase tracking-wider text-text-muted mb-1">{if bad { "Error" } else { "Note" }}</div>
                    <div class="font-mono text-sm text-text-primary">{shown}</div>
                    {forge.then(|| view! {
                        <button class="btn-primary text-xs px-4 py-2 mt-3 press" on:click=move |_| {
                            d.error.set(None);
                            d.warning.set(None);
                            d.step.set(0);
                            d.import_flow.set(true);
                        }>"Import server instead"</button>
                    })}
                </div>
                {error.is_some().then(|| view! {
                    <button class="text-red-300 hover:text-red-200" on:click=move |_| {
                        d.error.set(None);
                        d.warning.set(None);
                        d.preset_error.set(None);
                    }>"✕"</button>
                })}
            </div>
            {(warning.is_some() && error.is_none()).then(|| view! {
                <div class="mt-3 flex items-center justify-between gap-3">
                    <div class="text-xs text-text-muted font-mono">{link.map(|l| l.2)}</div>
                    {link.map(|(href, label, _)| view! {
                        <a href=href target="_blank" rel="noopener noreferrer" class="btn-secondary text-xs px-3 py-1.5">{label}</a>
                    })}
                </div>
            })}
        </div>
    })
}

fn import_step(d: Dialog) -> impl IntoView {
    view! {
        <div>
            <label class="block text-sm text-text-secondary font-mono mb-3">"Import existing server"</label>
            <p class="text-xs text-text-muted font-mono mb-4">"Choose a folder that contains an existing Minecraft server (with server.jar, server.properties, etc.). It will be copied into Nodexity."</p>
            <div class="space-y-4">
                <div>
                    <label class="block text-xs text-text-muted font-mono mb-1">"Server folder"</label>
                    <div class="flex gap-2">
                        <input type="text" prop:value=move || d.import_path.get().unwrap_or_default() readonly=true placeholder="No folder selected"
                            class="flex-1 bg-background-secondary border border-border px-4 py-3 text-text-primary font-mono text-sm rounded" />
                        <button type="button" class="btn-secondary disabled:opacity-50" class:press=move || !d.creating.get()
                            disabled=move || d.creating.get() on:click=move |_| d.choose_import_folder()>"Choose folder"</button>
                    </div>
                </div>
                <div>
                    <label class="block text-xs text-text-muted font-mono mb-1">"Server name (in Nodexity)"</label>
                    <input type="text" prop:value=move || d.import_name.get() on:input=move |e| d.import_name.set(event_target_value(&e))
                        placeholder="e.g. my-server" class=INPUT />
                </div>
            </div>
        </div>
    }
}

fn preset_step(d: Dialog) -> impl IntoView {
    let choice = move |value: Preset, title: &'static str, text: &'static str| view! {
        <button type="button" on:click=move |_| d.preset.set(value)
            class=move || format!("p-3 text-left rounded border transition-colors {}",
                if d.preset.get() == value { "border-accent bg-accent/10" } else { "border-border hover:border-accent/50" })
            disabled=move || d.creating.get()>
            <span class="font-mono font-medium text-text-primary">{title}</span>
            <p class="text-xs text-text-muted mt-0.5">{text}</p>
        </button>
    };
    view! {
        <div>
            <label class="block text-sm text-text-secondary font-mono mb-3">"Let’s make your first server"</label>
            <p class="text-xs text-text-muted font-mono mb-4">"Pick how you want to play, name your server, and create it. Nodexity downloads and prepares the files for you. Use Custom setup if you need a specific server type."</p>
            <div class="space-y-4">
                <div>
                    <div class=SECTION>"Preset"</div>
                    <div class="grid grid-cols-1 gap-2">
                        {choice(Preset::PaperPlugins, "Paper + Plugins", "Tools for permissions, building, and world preparation. Includes EssentialsX, LuckPerms, WorldEdit, and Chunky.")}
                        {choice(Preset::Vanilla, "Vanilla", "The original Minecraft experience. A simple choice for a first server.")}
                        {choice(Preset::JavaBedrock, "Java + Bedrock", "Geyser & Floodgate — Bedrock players can join")}
                    </div>
                </div>
                <div>
                    <label class="block text-xs text-text-muted font-mono mb-1">"Server name"</label>
                    <input type="text" prop:value=move || d.name.get() on:input=move |e| d.name.set(event_target_value(&e))
                        placeholder="My Server" class=INPUT disabled=move || d.creating.get() />
                </div>
                <div>
                    <label class="block text-xs text-text-muted font-mono mb-1">"Version"</label>
                    <div class="flex items-center gap-2">
                        <select class="select-custom flex-1"
                            on:change=move |e| d.preset_version.set(Some(event_target_value(&e)).filter(|v| !v.is_empty()))
                            disabled=move || d.creating.get() || d.preset_loading.get() || d.preset_versions.with(Vec::is_empty)>
                            {move || {
                                let list = d.preset_versions.get();
                                if list.is_empty() {
                                    view! { <option value="">"Latest"</option> }.into_any()
                                } else {
                                    list.into_iter().map(|v| {
                                        let value = v.clone();
                                        let mine = v.clone();
                                        let shown = d.preset_needs.with(|n| javafit::label(&v, n));
                                        view! { <option value=value prop:selected=move || d.preset_version.with(|p| p.as_ref() == Some(&mine))>{shown}</option> }
                                    }).collect_view().into_any()
                                }
                            }}
                        </select>
                        {move || if d.preset_loading.get() {
                            view! { <span class="text-xs text-text-muted font-mono">"Loading..."</span> }.into_any()
                        } else {
                            view! {
                                <button type="button" class="btn-secondary text-xs" class:press=move || !d.creating.get()
                                    disabled=move || d.creating.get() on:click=move |_| d.load_preset_versions()>"Refresh"</button>
                            }.into_any()
                        }}
                    </div>
                </div>
                {ram_field(d)}
                {port_field(d)}
                {auto_start_field(d)}
            </div>
        </div>
    }
}

fn ram_field(d: Dialog) -> impl IntoView {
    view! {
        <div class="text-text-secondary font-mono text-sm">
            <label class="block mb-2 text-text-primary">"Server memory: " {move || d.ram.get()} " GB"</label>
            <div class="flex items-center gap-4 relative">
                <div class="flex-1 relative h-2">
                    // Filled part, stopping just before the thumb.
                    <div class="ram-fill absolute inset-y-0 left-0 h-2 bg-accent rounded-l-lg pointer-events-none"
                        style=move || format!("width: min(calc({}% - 9px), calc(100% - 18px)); z-index: 1",
                            f64::from(d.ram.get()) / f64::from(d.max_ram.get().max(1)) * 100.0)></div>
                    <input type="range" min="1" max=move || d.max_ram.get().to_string()
                        prop:value=move || { d.max_ram.track(); d.ram.get().to_string() }
                        on:input=move |e| { if let Ok(v) = event_target_value(&e).parse() { d.ram.set(v); } }
                        disabled=move || d.creating.get()
                        class="absolute inset-0 w-full h-2 appearance-none cursor-pointer slider-custom bg-transparent" style="z-index: 5" />
                </div>
            </div>
            <div class="flex justify-between text-xs text-text-muted font-mono mt-1">
                <span>"1GB"</span>
                <span>{move || d.max_ram.get()} "GB"</span>
            </div>
        </div>
    }
}

fn port_field(d: Dialog) -> impl IntoView {
    view! {
        <div class="text-text-secondary font-mono text-sm">
            <label class="block mb-2 text-text-primary">"Connection port"</label>
            <input type="number" min="1024" max="65535" prop:value=move || d.port.get().to_string()
                on:input=move |e| d.port_typed(event_target_value(&e).parse().unwrap_or(0))
                disabled=move || d.creating.get() class=INPUT />
            <p class="text-xs text-text-muted mt-1">"Recommended: 25565 (1024-65535)"</p>
        </div>
    }
}

fn auto_start_field(d: Dialog) -> impl IntoView {
    view! {
        <div class="flex items-start justify-between text-text-secondary font-mono text-sm">
            <div class="text-left">
                <span>"Auto start server"</span>
                <p class="text-xs text-text-muted">"Launch immediately after creation"</p>
            </div>
            // Like `parts::ToggleSwitch`, but it can be disabled.
            <label class=move || if d.creating.get() { "switch switch-disabled " } else { "switch  " }>
                <input class="toggle" type="checkbox" aria-label="Auto-start server" prop:checked=move || d.auto_start.get()
                    on:change=move |e| d.auto_start.set(event_target_checked(&e)) disabled=move || d.creating.get() />
                <span class="slider"></span>
                <span class="card-side"></span>
            </label>
        </div>
    }
}

fn type_card(d: Dialog, k: Kind) -> impl IntoView {
    // Only game server cards carry the extra notes.
    let note = (k.category == "server")
        .then(|| match k.id {
            "spigot" => Some("⚠️ May require BuildTools"),
            "forge" => Some("⚠️ May require manual setup"),
            _ => None,
        })
        .flatten();
    view! {
        <button on:click=move |_| d.select_type(k.id) disabled=move || d.creating.get()
            class=move || format!("relative p-4 rounded-lg border-2 transition-all text-left h-full flex flex-col {} disabled:opacity-50 disabled:cursor-not-allowed relative z-10{}",
                if d.kind.get() == k.id { k.selected } else { "border-border bg-background-secondary hover:border-border/80" },
                if d.creating.get() { "" } else { " press" })
            style="pointer-events: auto">
            <div class="flex items-start gap-3">
                <span class="text-2xl">{k.icon}</span>
                <div class="flex-1 min-w-0">
                    <div class="font-mono font-semibold text-text-primary text-sm mb-1">
                        {k.name}
                        {(k.id == "paper").then(|| view! { <span class="ml-2 text-xs text-accent">"(Recommended)"</span> })}
                    </div>
                    <div class="text-xs text-text-muted font-mono">{k.description}</div>
                    {note.map(|note| view! { <div class="mt-1 text-[10px] text-yellow-400/80 font-mono">{note}</div> })}
                </div>
                {move || (d.kind.get() == k.id).then(|| view! {
                    <div class="h-5 w-5 rounded-full bg-accent flex items-center justify-center pop-in">{check("w-3 h-3 text-background")}</div>
                })}
            </div>
        </button>
    }
}

fn type_step(d: Dialog) -> impl IntoView {
    let cards = move |category: &'static str| KINDS.iter().filter(|k| k.category == category).map(|k| type_card(d, *k)).collect_view();
    let other = move |icon: &'static str, title: &'static str, text: &'static str, run: fn(Dialog)| view! {
        <button type="button" on:click=move |_| run(d) disabled=move || d.creating.get() class=OTHER_CARD
            class:press=move || !d.creating.get() style="pointer-events: auto">
            <div class="flex items-start gap-3">
                <span class="text-2xl">{icon}</span>
                <div class="flex-1 min-w-0">
                    <div class="font-mono font-semibold text-text-primary text-sm mb-1">{title}</div>
                    <div class="text-xs text-text-muted font-mono">{text}</div>
                </div>
            </div>
        </button>
    };
    view! {
        <div>
            <label class="block text-sm text-text-secondary font-mono mb-3">"Server Type"</label>
            <div class="space-y-4">
                <div>
                    <div class=SECTION>"Game Servers"</div>
                    <div class="grid grid-cols-2 gap-3 items-stretch">{cards("server")}</div>
                </div>
                <div>
                    <div class=SECTION>"Proxy Servers"</div>
                    <div class="grid grid-cols-3 gap-3 items-stretch">{cards("proxy")}</div>
                </div>
                <div>
                    <div class=SECTION>"Other"</div>
                    <div class="grid grid-cols-3 gap-3 items-stretch">
                        {cards("manual")}
                        {other("✨", "Presets", "Recommended setup", |d| {
                            d.preset_flow.set(true);
                            d.import_flow.set(false);
                            d.error.set(None);
                            d.warning.set(None);
                            d.preset_error.set(None);
                        })}
                        {other("📥", "Import", "Import existing server", |d| d.import_flow.set(true))}
                    </div>
                </div>
            </div>
        </div>
    }
}

fn jar_step(d: Dialog) -> impl IntoView {
    view! {
        <div>
            <label class="block text-sm text-text-secondary font-mono mb-2">"JAR File"</label>
            <div class="flex gap-2">
                <input type="text" prop:value=move || d.jar.get().unwrap_or_default() placeholder="No file selected" readonly=true
                    class="flex-1 bg-background-secondary border border-border px-4 py-3 text-text-primary font-mono text-sm rounded relative z-10"
                    style="pointer-events: auto" />
                <button on:click=move |_| d.select_jar() disabled=move || d.creating.get()
                    class="btn-secondary disabled:opacity-50 disabled:cursor-not-allowed relative z-10"
                    class:press=move || !d.creating.get() style="pointer-events: auto">"Browse"</button>
            </div>
            {move || d.jar.get().map(|path| view! {
                <p class="text-xs text-text-muted font-mono mt-2">"Selected: " {path.rsplit(['/', '\\']).next().unwrap_or_default().to_string()}</p>
            })}
        </div>
    }
}

/// Proxies work with a range of Minecraft versions: "1.20.4" reads "MC 1.20+".
fn compatibility(version: &str) -> Option<String> {
    let (major, rest) = version.split_once('.')?;
    let minor: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let digits = !major.is_empty() && major.chars().all(|c| c.is_ascii_digit());
    (digits && !minor.is_empty()).then(|| format!("MC {major}.{minor}+"))
}

fn version_button(d: Dialog, version: String, latest: bool) -> impl IntoView {
    let mine = StoredValue::new(version.clone());
    let selected = Memo::new(move |_| d.version.with(|v| v.as_deref() == Some(mine.get_value().as_str())));
    let proxy = matches!(d.kind.get_untracked(), "velocity" | "waterfall" | "bungeecord");
    view! {
        <button on:click=move |_| {
                if !d.creating.get_untracked() {
                    d.version.set(Some(mine.get_value()));
                }
            }
            disabled=move || d.creating.get()
            class=move || format!("relative p-3 rounded border-2 transition-all text-center font-mono text-sm {} disabled:opacity-50 disabled:cursor-not-allowed relative z-10{}",
                if selected.get() { "border-accent bg-accent/10 text-accent" } else { "border-border bg-background hover:border-border/80 text-text-primary" },
                if d.creating.get() { "" } else { " press" })
            style="pointer-events: auto">
            <div class="flex flex-col items-center gap-1">
                <span>{version.clone()}</span>
                {d.needs.with_untracked(|n| n.get(&version).copied()).map(|java| view! { <span class="text-[10px] text-yellow-400">"Needs Java "{java}</span> })}
                {compatibility(&version).filter(|_| proxy).map(|text| view! { <span class="text-[10px] text-text-muted opacity-75">{text}</span> })}
            </div>
            {latest.then(|| view! { <span class="absolute -top-1 -right-1 bg-accent text-background text-[10px] px-1.5 py-0.5 rounded font-mono">"LATEST"</span> })}
            {move || selected.get().then(|| view! { <div class="absolute top-1 right-1 pop-in">{check("w-4 h-4 text-accent")}</div> })}
        </button>
    }
}

fn version_step(d: Dialog) -> impl IntoView {
    view! {
        <div>
            <label class="block text-sm text-text-secondary font-mono mb-3">"Version"</label>
            {move || if d.loading_versions.get() {
                view! { <div class="text-text-muted font-mono text-sm py-8 text-center">"Loading versions..."</div> }.into_any()
            } else if d.versions.with(Vec::is_empty) {
                view! { <div class="text-red-400 font-mono text-sm py-8 text-center">"Failed to load versions. Please try again."</div> }.into_any()
            } else {
                view! {
                    <div class="max-h-[320px] overflow-y-auto custom-scrollbar border border-border rounded-lg p-3 bg-background-secondary">
                        <div class="grid grid-cols-4 gap-2">
                            {d.versions.get().into_iter().enumerate().map(|(i, v)| version_button(d, v, i == 0)).collect_view()}
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
}

fn settings_step(d: Dialog) -> impl IntoView {
    let name_input = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if let Some(input) = name_input.get() {
            let _ = input.focus();
        }
    });
    view! {
        <div>
            <label class="block text-sm text-text-secondary font-mono mb-2">"Server Name"</label>
            // Spaces are kept in the server name.
            <input type="text" node_ref=name_input prop:value=move || d.name.get() on:input=move |e| d.name.set(event_target_value(&e))
                placeholder="My Server" class=format!("{INPUT} relative z-10") disabled=move || d.creating.get()
                on:keydown=move |e| {
                    if e.key() == "Enter" && !d.creating.get_untracked() {
                        d.create();
                    } else if e.key() == "Escape" {
                        d.cancel();
                    }
                }
                style="pointer-events: auto" />
        </div>
        {ram_field(d)}
        {port_field(d)}
        {auto_start_field(d)}
    }
}

fn footer(d: Dialog) -> impl IntoView {
    let creating = move || d.creating.get();
    let step = Memo::new(move |_| d.step.get());
    let import = Memo::new(move |_| d.import_flow.get());
    let preset = Memo::new(move |_| d.preset_flow.get());
    let side = "btn-secondary disabled:opacity-50 disabled:cursor-not-allowed relative z-10";
    let action = move |disabled: Signal<bool>, label: Signal<&'static str>, run: fn(Dialog)| view! {
        <button on:click=move |_| run(d) disabled=move || disabled.get()
            class="btn-primary flex-1 disabled:opacity-50 disabled:cursor-not-allowed relative z-10"
            class:press=move || !disabled.get() style="pointer-events: auto">{move || label.get()}</button>
    };
    let no_source = move || if d.kind.get() == "manual" { d.jar.with(Option::is_none) } else { d.version.with(Option::is_none) };
    let no_name = move || d.name.with(|n| n.trim().is_empty());
    view! {
        <div class="flex gap-3 mt-8 relative z-10">
            {move || (step.get() > 0 || import.get() || preset.get()).then(|| view! {
                <button on:click=move |_| {
                        if d.import_flow.get_untracked() {
                            d.import_flow.set(false);
                            d.error.set(None);
                            d.preset_error.set(None);
                        } else if d.preset_flow.get_untracked() {
                            d.preset_flow.set(false);
                            d.preset_error.set(None);
                        } else {
                            d.step.update(|s| *s = s.saturating_sub(1));
                        }
                    }
                    disabled=creating class=side class:press=move || !creating() style="pointer-events: auto">"Back"</button>
            })}
            {move || if import.get() {
                action(
                    Signal::derive(move || creating() || d.import_path.with(Option::is_none) || d.import_name.with(|n| n.trim().is_empty())),
                    Signal::derive(move || if creating() { "Importing..." } else { "Next" }),
                    Dialog::import,
                ).into_any()
            } else if preset.get() {
                action(
                    Signal::derive(move || creating() || no_name()
                        || (d.preset_versions.with(|v| !v.is_empty()) && d.preset_version.with(Option::is_none))),
                    Signal::derive(move || if creating() { "Creating..." } else { "Create server" }),
                    Dialog::create_preset,
                ).into_any()
            } else if step.get() < 2 {
                action(
                    Signal::derive(move || creating() || (d.step.get() == 1 && no_source())),
                    Signal::derive(|| "Next"),
                    |d| d.step.update(|s| *s = (*s + 1).min(2)),
                ).into_any()
            } else {
                action(
                    Signal::derive(move || creating() || no_name() || no_source()),
                    Signal::derive(move || if creating() { "Creating..." } else { "Create server" }),
                    Dialog::create,
                ).into_any()
            }}
            <button on:click=move |_| d.cancel() disabled=creating class=side class:press=move || !creating() style="pointer-events: auto">"Cancel"</button>
        </div>
    }
}
