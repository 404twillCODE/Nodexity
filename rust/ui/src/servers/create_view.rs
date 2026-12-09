//! Markup of the create / import dialog: one screen, everything visible.
use crate::{javafit, look, setup::SetupProgress};
use super::create::{random, Dialog, Extra};
use leptos::{portal::Portal, prelude::*};

/// (id, name). The first five are always shown.
const KINDS: [(&str, &str); 10] = [
    ("paper", "Paper"), ("vanilla", "Vanilla"), ("fabric", "Fabric"), ("purpur", "Purpur"), ("forge", "Forge"),
    ("spigot", "Spigot"), ("velocity", "Velocity"), ("waterfall", "Waterfall"), ("bungeecord", "BungeeCord"), ("manual", "My own JAR"),
];
const COMMON: usize = 5;

fn about(kind: &str) -> &'static str {
    match kind {
        "paper" => "Fast, and takes plugins. The usual choice.",
        "vanilla" => "Minecraft exactly as Mojang makes it.",
        "fabric" => "Light mod loader.",
        "purpur" => "Paper with many more settings.",
        "forge" => "Mod loader. May need a manual install step.",
        "spigot" => "Older plugin server. New versions may need BuildTools.",
        "velocity" => "A proxy that joins several servers together.",
        "waterfall" => "A BungeeCord proxy fork.",
        "bungeecord" => "The original proxy.",
        _ => "Use a server file you already have.",
    }
}

/// On `<body>`, outside the page and its animations.
pub fn modal(d: Dialog) -> impl IntoView {
    view! { <Portal><Modal d=d /></Portal> }
}

#[component]
fn Modal(d: Dialog) -> impl IntoView {
    let creating = Memo::new(move |_| d.creating.get());
    let import = Memo::new(move |_| d.import_flow.get());
    view! {
        <div class="nodexity-app app-modal-layer create-layer"
            class:reduce-motion=move || d.app.setting_bool("reduceAnimations", false)>
            <div class="create-shade" on:click=move |_| if !d.creating.get_untracked() { d.cancel() }></div>
            <div class="create" role="dialog" aria-label="Create server">
                <header>
                    <h2>{move || if import.get() { "Import a server" } else { "Create server" }}</h2>
                    <button type="button" class="create-close" aria-label="Close" disabled=move || creating.get() on:click=move |_| d.cancel()>"✕"</button>
                </header>
                {move || if creating.get() {
                    view! { <div class="app-create-progress"><SetupProgress status=d.status title="Preparing your next world" /></div> }.into_any()
                } else if import.get() {
                    import_form(d).into_any()
                } else {
                    form(d).into_any()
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
    view! {
        <div class="create-picture">
            // Rebuilt on each change, which replays its flip.
            {move || {
                let (symbol, color) = d.looks.get();
                view! { <span class="create-tile">{look::tile(symbol, color)}</span> }
            }}
            <div>
                <button type="button" class="chip" on:click=move |_| d.looks.set((random(look::SYMBOLS.len()), random(look::COLORS.len())))>"⟳ Randomize"</button>
                <button type="button" class="chip" aria-pressed=move || customizing.get().to_string() on:click=move |_| customizing.update(|c| *c = !*c)>"✎ Customize"</button>
            </div>
        </div>
        <Show when=move || customizing.get()>
            <div class="create-custom">
                <div class="icon-colors">
                    {look::COLORS.iter().enumerate().map(|(index, &(id, ..))| view! {
                        <button type="button" aria-label=id title=id style=look::background(index)
                            aria-pressed=move || (d.looks.get().1 == index).to_string()
                            on:click=move |_| d.looks.update(|l| l.1 = index)></button>
                    }).collect_view()}
                </div>
                <div class="icon-symbols">
                    {look::SYMBOLS.iter().enumerate().map(|(index, &(_, name, ..))| view! {
                        <button type="button" aria-label=name title=name aria-pressed=move || (d.looks.get().0 == index).to_string()
                            on:click=move |_| d.looks.update(|l| l.0 = index)>
                            <span class="server-icon">{look::symbol_art(index)}</span>
                        </button>
                    }).collect_view()}
                </div>
            </div>
        </Show>
    }
}

fn kinds(d: Dialog) -> impl IntoView {
    let all = RwSignal::new(false);
    view! {
        <div class="chips">
            {KINDS.iter().enumerate().map(|(index, &(id, name))| view! {
                <button type="button" class="chip" class:is-hidden=move || { index >= COMMON && !all.get() && d.kind.get() != id }
                    aria-pressed=move || (d.kind.get() == id).to_string() on:click=move |_| d.select_type(id)>{name}</button>
            }).collect_view()}
            <button type="button" class="chip is-quiet" on:click=move |_| all.update(|a| *a = !*a)>{move || if all.get() { "Less" } else { "More…" }}</button>
        </div>
        <p class="create-hint">{move || about(d.kind.get())}</p>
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
                <i aria-hidden="true">"⌄"</i>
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

fn form(d: Dialog) -> impl IntoView {
    let manual = Memo::new(move |_| d.kind.get() == "manual");
    let paper = Memo::new(move |_| d.kind.get() == "paper");
    let ready = move || if manual.get() { d.jar.with(Option::is_some) } else { d.version.with(Option::is_some) };
    view! {
        <div class="create-body custom-scrollbar">
            {messages(d)}
            {picture(d)}
            <label for="create-name">"Name"</label>
            <input id="create-name" type="text" prop:value=move || d.name.get() placeholder=move || d.suggested_name()
                on:input=move |e| d.name.set(event_target_value(&e))
                on:keydown=move |e| if e.key() == "Escape" { d.cancel() } />
            <label>"Server type"</label>
            {kinds(d)}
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
            <Show when=move || paper.get()>
                <label>"Extras"</label>
                <div class="chips">
                    {[(Extra::None, "None"), (Extra::Plugins, "Useful plugins"), (Extra::Bedrock, "Bedrock players")].map(|(extra, name)| view! {
                        <button type="button" class="chip" aria-pressed=move || (d.extra.get() == extra).to_string()
                            on:click=move |_| d.extra.set(extra)>{name}</button>
                    }).collect_view()}
                </div>
                <p class="create-hint">{move || match d.extra.get() {
                    Extra::None => "A plain server. Add plugins whenever you like.",
                    Extra::Plugins => "EssentialsX, LuckPerms, WorldEdit and Chunky.",
                    Extra::Bedrock => "Geyser and Floodgate, so phones and consoles can join.",
                }}</p>
            </Show>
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
            <button type="button" class="create-link" on:click=move |_| { d.error.set(None); d.warning.set(None); d.import_flow.set(true); }>"Import a server"</button>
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
            <button type="button" class="create-link" on:click=move |_| { d.error.set(None); d.import_flow.set(false); }>"← Back"</button>
            <button type="button" class="create-go" disabled=move || d.import_path.with(Option::is_none) || d.import_name.with(|n| n.trim().is_empty())
                on:click=move |_| d.import()>"Import server"</button>
        </footer>
    }
}
