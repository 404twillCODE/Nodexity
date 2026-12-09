//! Markup of the create / import dialog: one screen, everything visible.
use crate::{javafit, look};
use super::create::{random, Dialog, Extra};
use leptos::{portal::Portal, prelude::*};

/// (id, name, about, block colour)
const GAME: [(&str, &str, &str, &str); 6] = [
    ("paper", "Paper", "Fast, with plugins. The usual choice.", "#5ee08a"),
    ("vanilla", "Vanilla", "Minecraft exactly as Mojang makes it.", "#8a5a34"),
    ("fabric", "Fabric", "Light mod loader.", "#d9c7a3"),
    ("purpur", "Purpur", "Paper with many more settings.", "#a95ae8"),
    ("forge", "Forge", "Mods. May need a manual step.", "#e8742a"),
    ("spigot", "Spigot", "Older plugin server. May need BuildTools.", "#ffd23c"),
];
const PROXY: [(&str, &str, &str, &str); 3] = [
    ("velocity", "Velocity", "Modern proxy.", "#46b4ea"),
    ("waterfall", "Waterfall", "BungeeCord fork.", "#2fbf9f"),
    ("bungeecord", "BungeeCord", "The original proxy.", "#d9a441"),
];

fn about(kind: &str) -> &'static str {
    GAME.iter().chain(PROXY.iter()).find(|k| k.0 == kind).map_or("Use a server file you already have.", |k| k.2)
}

/// On `<body>`, outside the page and its animations.
pub fn modal(d: Dialog) -> impl IntoView {
    view! { <Portal><Modal d=d /></Portal> }
}

#[component]
fn Modal(d: Dialog) -> impl IntoView {
    let creating = Memo::new(move |_| d.creating.get());
    let import = Memo::new(move |_| d.import_flow.get());
    let picked = Memo::new(move |_| d.picked.get());
    view! {
        <div class="nodexity-app app-modal-layer create-layer"
            class:reduce-motion=move || d.app.setting_bool("reduceAnimations", false)>
            <div class="create-shade" on:click=move |_| if !d.creating.get_untracked() { d.cancel() }></div>
            <div class="create" class:is-types=move || !picked.get() && !import.get() role="dialog" aria-label="Create server">
                <header>
                    <h2>{move || if import.get() { "Import a server" } else { "Create server" }}</h2>
                    <button type="button" class="create-close" aria-label="Close" disabled=move || creating.get() on:click=move |_| d.cancel()>"✕"</button>
                </header>
                {move || if creating.get() {
                    making(d).into_any()
                } else if import.get() {
                    import_form(d).into_any()
                } else if picked.get() {
                    form(d).into_any()
                } else {
                    types(d).into_any()
                }}
            </div>
        </div>
    }
}

fn messages(d: Dialog) -> impl IntoView {
    view! {
        {move || d.error.get().map(|error| view! { <div class="create-note is-bad" role="alert">{error}</div> })}
        {move || d.warning.get().map(|warning| view! { <div class="create-note">{warning}</div> })}
    }
}

fn picture(d: Dialog) -> impl IntoView {
    let customizing = RwSignal::new(false);
    let looks = Signal::derive(move || { let (symbol, color) = d.looks.get(); (symbol, color, d.image.get()) });
    let name = Signal::derive(move || d.name.with(|n| if n.is_empty() { d.suggested_name() } else { n.clone() }));
    let change = Callback::new(move |change: look::Change| match change {
        look::Change::Color(color) => d.looks.update(|l| l.1 = color),
        look::Change::Symbol(symbol) => {
            d.looks.update(|l| l.0 = symbol);
            d.image.set(None);
        }
        look::Change::Image(image) => d.image.set(image),
    });
    view! {
        <div class="create-picture">
            // Rebuilt on each change, which replays its flip.
            {move || {
                let (symbol, color, image) = looks.get();
                view! { <span class="create-tile">{look::tile(symbol, color, image)}</span> }
            }}
            <div>
                <button type="button" class="chip" on:click=move |_| { d.image.set(None); d.looks.set((random(look::SYMBOLS.len()), random(look::COLORS.len()))); }>"⟳ Randomize"</button>
                <button type="button" class="chip" on:click=move |_| customizing.set(true)>"✎ Customize"</button>
            </div>
        </div>
        {move || customizing.get().then(|| view! { <Portal>{look::chooser(customizing, looks, name, change)}</Portal> })}
    }
}

/// While the server is being downloaded and set up.
fn making(d: Dialog) -> impl IntoView {
    let (symbol, color) = d.looks.get_untracked();
    let name = d.name.with_untracked(|n| if n.is_empty() { d.suggested_name() } else { n.clone() });
    view! {
        <div class="making">
            <div class="making-stage">
                <span class="making-tile">{look::tile(symbol, color, d.image.get_untracked())}</span>
                <div class="making-blocks" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></div>
            </div>
            <h3>{format!("Building {name}")}</h3>
            <p role="status" aria-live="polite">{move || d.status.get()}</p>
            <div class="making-bar" aria-hidden="true"><i></i></div>
            <small>"Downloads can take a few minutes. Keep Nodexity open."</small>
        </div>
    }
}

fn choose(d: Dialog, kind: &'static str, preset: bool) {
    d.select_type(kind);
    d.preset.set(preset);
    d.extra.set(if preset { Extra::Plugins } else { Extra::None });
    d.error.set(None);
    d.picked.set(true);
}

/// A card on the first screen: a little block, a name and a line about it.
fn card(name: &'static str, text: &'static str, color: &'static str, run: impl Fn() + 'static) -> impl IntoView {
    view! {
        <button type="button" class="type-card" style=format!("--c: {color}") on:click=move |_| run()>
            <span class="type-block" aria-hidden="true"><i></i><i></i><i></i></span>
            <span><strong>{name}</strong><small>{text}</small></span>
        </button>
    }
}

fn types(d: Dialog) -> impl IntoView {
    let cards = move |list: &'static [(&str, &str, &str, &str)]| list.iter()
        .map(|&(id, name, text, color)| card(name, text, color, move || choose(d, id, false)))
        .collect_view();
    view! {
        <div class="create-body custom-scrollbar">
            <label>"Game servers"</label>
            <div class="type-grid is-two">{cards(&GAME)}</div>
            <label>"Proxy servers"</label>
            <div class="type-grid">{cards(&PROXY)}</div>
            <label>"Other"</label>
            <div class="type-grid">
                {card("Manual", "Use your own JAR.", "#9aa4b2", move || choose(d, "manual", false))}
                {card("Presets", "Ready-made setups.", "#7ff0e6", move || choose(d, "paper", true))}
                {card("Import", "A server you already have.", "#ff6b8a", move || d.import_flow.set(true))}
            </div>
        </div>
    }
}

/// A dropdown rather than a wall of buttons.
fn versions(d: Dialog) -> impl IntoView {
    let open = RwSignal::new(false);
    view! {
        <div class="picker" class:is-open=move || open.get()>
            <button type="button" class="picker-button" aria-expanded=move || open.get().to_string()
                disabled=move || d.loading_versions.get() || d.versions.with(Vec::is_empty)
                on:click=move |_| open.update(|o| *o = !*o)>
                <span>{move || if d.loading_versions.get() {
                    "Loading versions…".to_string()
                } else {
                    d.version.get().unwrap_or_else(|| "No versions found".to_string())
                }}</span>
                <i aria-hidden="true"></i>
            </button>
            <Show when=move || open.get()>
                <div class="picker-list custom-scrollbar" role="listbox">
                    {move || d.versions.get().into_iter().map(|v| {
                        let (mine, pick) = (v.clone(), v.clone());
                        let shown = d.needs.with(|n| javafit::label(&v, n));
                        view! {
                            <button type="button" role="option" aria-selected=move || d.version.with(|c| c.as_ref() == Some(&mine)).to_string()
                                on:click=move |_| { d.version.set(Some(pick.clone())); open.set(false); }>{shown}</button>
                        }
                    }).collect_view()}
                </div>
            </Show>
        </div>
    }
}

fn presets(d: Dialog) -> impl IntoView {
    let choices = [("Paper + Plugins", "paper", Extra::Plugins), ("Vanilla", "vanilla", Extra::None), ("Java + Bedrock", "paper", Extra::Bedrock)];
    view! {
        <label>"Preset"</label>
        <div class="chips">
            {choices.map(|(name, kind, extra)| view! {
                <button type="button" class="chip" aria-pressed=move || (d.kind.get() == kind && d.extra.get() == extra).to_string()
                    on:click=move |_| { d.select_type(kind); d.extra.set(extra); }>{name}</button>
            }).collect_view()}
        </div>
        <p class="create-hint">{move || match d.extra.get() {
            Extra::None => "The original game, nothing added.",
            Extra::Plugins => "EssentialsX, LuckPerms, WorldEdit and Chunky.",
            Extra::Bedrock => "Geyser and Floodgate, so phones and consoles can join.",
        }}</p>
    }
}

fn form(d: Dialog) -> impl IntoView {
    let manual = Memo::new(move |_| d.kind.get() == "manual");
    let preset = Memo::new(move |_| d.preset.get());
    let ready = move || if manual.get() { d.jar.with(Option::is_some) } else { d.version.with(Option::is_some) };
    view! {
        <div class="create-body custom-scrollbar">
            {messages(d)}
            <div class="create-top">
                {picture(d)}
                <div>
                    <label for="create-name">"Name"</label>
                    <input id="create-name" type="text" prop:value=move || d.name.get() placeholder=move || d.suggested_name()
                        on:input=move |e| d.name.set(event_target_value(&e))
                        on:keydown=move |e| if e.key() == "Escape" { d.cancel() } />
                    <p class="create-hint">{move || about(d.kind.get())}</p>
                </div>
            </div>
            {move || preset.get().then(|| presets(d))}
            {move || if manual.get() {
                view! {
                    <label>"Server file"</label>
                    <div class="create-row">
                        <input type="text" readonly=true placeholder="No file selected" prop:value=move || d.jar.get().unwrap_or_default() />
                        <button type="button" class="chip" on:click=move |_| d.select_jar()>"Browse"</button>
                    </div>
                }.into_any()
            } else {
                view! { <label>"Game version"</label> {versions(d)} }.into_any()
            }}
            <label>"Memory "<b>{move || format!("{} GB", d.ram.get())}</b></label>
            <input type="range" class="create-range" aria-label="Server memory" min="1" max=move || d.max_ram.get().to_string()
                prop:value=move || { d.max_ram.track(); d.ram.get().to_string() }
                style=move || format!("--fill: {}%", f64::from(d.ram.get().saturating_sub(1)) / f64::from(d.max_ram.get().saturating_sub(1).max(1)) * 100.0)
                on:input=move |e| if let Ok(v) = event_target_value(&e).parse() { d.ram.set(v) } />
            <div class="create-row">
                <div>
                    <label for="create-port">"Port"</label>
                    <input id="create-port" type="number" min="1024" max="65535" prop:value=move || d.port.get().to_string()
                        on:input=move |e| d.port_typed(event_target_value(&e).parse().unwrap_or(0)) />
                </div>
                <div>
                    <label>"After creating"</label>
                    <button type="button" class="chip is-wide" aria-pressed=move || d.auto_start.get().to_string()
                        on:click=move |_| d.auto_start.update(|a| *a = !*a)>"Start it right away"</button>
                </div>
            </div>
            {move || d.port_message.get().map(|message| view! { <p class="create-hint">{message}</p> })}
        </div>
        <footer>
            <button type="button" class="create-back" on:click=move |_| { d.error.set(None); d.warning.set(None); d.picked.set(false); }>"Back"</button>
            <button type="button" class="create-go" disabled=move || !ready() on:click=move |_| d.create()>"＋ Create server"</button>
        </footer>
    }
}

fn import_form(d: Dialog) -> impl IntoView {
    view! {
        <div class="create-body custom-scrollbar">
            {messages(d)}
            <button type="button" class="create-drop" on:click=move |_| d.choose_import_folder()>
                <span aria-hidden="true">"📁"</span>
                <strong>{move || d.import_path.get().unwrap_or_else(|| "Choose your server folder".into())}</strong>
                <small>"The folder with server.jar and server.properties. It is copied, so the original stays as it is."</small>
            </button>
            <label for="import-name">"Name"</label>
            <input id="import-name" type="text" placeholder="e.g. my-server" prop:value=move || d.import_name.get()
                on:input=move |e| d.import_name.set(event_target_value(&e)) />
        </div>
        <footer>
            <button type="button" class="create-back" on:click=move |_| { d.error.set(None); d.import_flow.set(false); }>"Back"</button>
            <button type="button" class="create-go" disabled=move || d.import_path.with(Option::is_none) || d.import_name.with(|n| n.trim().is_empty())
                on:click=move |_| d.import()>"Import server"</button>
        </footer>
    }
}
