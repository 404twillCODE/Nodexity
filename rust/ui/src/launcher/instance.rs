//! One instance: a big name over the world, Play, and three tabs: what is installed, the game's log,
//! and its settings.
use super::{block, call, failed, kind_of, library::PlayButton, percent, playtime, use_lc, Inst, Item, Nav, Phase};
use crate::{parts::ToggleSwitch, state::{use_app, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Content,
    Log,
    Settings,
}

fn save(id: String, changes: Value) {
    let lc = use_lc();
    let app = use_app();
    spawn_local(async move {
        let reply = call("update_instance", json!({ "id": id, "changes": changes })).await;
        match failed(&reply) {
            Some(e) => app.notify(Tone::Error, "Could not save", e),
            None => lc.refresh(),
        }
    });
}

#[component]
fn Progress(id: StoredValue<String>) -> impl IntoView {
    let lc = use_lc();
    let run = Memo::new(move |_| id.with_value(|id| lc.run(id)));
    view! {
        <Show when=move || id.with_value(|id| lc.phase(id)) == Phase::Busy>
            <div class="lc-progress" role="progressbar">
                <div class="lc-bar"><i style=move || format!("width: {}%", percent(&run.get()).unwrap_or(4))></i></div>
                <span>{move || {
                    let r = run.get();
                    let stage = if r.stage.is_empty() { r.message.clone() } else { r.stage.clone() };
                    match percent(&r) { Some(p) => format!("{stage} · {p}%"), None => stage }
                }}</span>
            </div>
        </Show>
    }
}

#[component]
fn ContentTab(id: StoredValue<String>, inst: Memo<Inst>) -> impl IntoView {
    let lc = use_lc();
    let app = use_app();
    let updates = RwSignal::new(Vec::<String>::new());
    let checking = RwSignal::new(false);
    let busy = Memo::new(move |_| id.with_value(|id| lc.phase(id)) != Phase::Idle);
    let check = move |_| {
        checking.set(true);
        spawn_local(async move {
            let reply = call("check_updates", json!({ "id": id.get_value() })).await;
            checking.try_set(false);
            if let Some(e) = failed(&reply) {
                app.notify(Tone::Error, "Could not check", e);
                return;
            }
            let files: Vec<String> = reply["updates"].as_array().into_iter().flatten().filter_map(|u| u["file"].as_str().map(String::from)).collect();
            if files.is_empty() {
                app.notify(Tone::Success, "Everything is up to date", "");
            }
            updates.try_set(files);
        });
    };
    let section = move |kind: &'static str, title: &'static str| {
        let items = Memo::new(move |_| inst.with(|i| i.content.iter().filter(|c| c.kind == kind).cloned().collect::<Vec<Item>>()));
        view! {
            <Show when=move || items.with(|l| !l.is_empty())>
                <section class="lc-section">
                    <h3>{title}<em>{move || items.with(Vec::len)}</em></h3>
                    <ul>
                        <For each=move || items.get() key=|c| c.file.clone() children=move |c: Item| {
                            let file = StoredValue::new(c.file.clone());
                            let on = Signal::derive(move || !file.with_value(|f| f.ends_with(".disabled")));
                            let has_update = move || updates.with(|u| file.with_value(|f| u.contains(f)));
                            view! {
                                <li class:is-off=move || !on.get()>
                                    <div>
                                        <strong>{c.title.clone()}</strong>
                                        <small>{if c.version_number.is_empty() { c.file.trim_end_matches(".disabled").to_string() } else { c.version_number.clone() }}
                                            {c.dependency.then_some(" · needed by another")}</small>
                                    </div>
                                    {move || has_update().then(|| view! {
                                        <button type="button" class="chip" on:click=move |_| {
                                            let (id, f) = (id.get_value(), file.get_value());
                                            spawn_local(async move {
                                                let r = call("update_content", json!({ "id": id, "file": f })).await;
                                                match failed(&r) {
                                                    Some(e) => app.notify(Tone::Error, "Could not update", e),
                                                    None => { app.notify(Tone::Success, "Updated", ""); updates.try_update(|u| u.retain(|x| *x != f)); lc.refresh(); }
                                                }
                                            });
                                        }>"Update"</button>
                                    })}
                                    <ToggleSwitch checked=on label="Use this file" on_change=move |next| {
                                        let (id, f) = (id.get_value(), file.get_value());
                                        spawn_local(async move {
                                            let r = call("set_content_enabled", json!({ "id": id, "file": f, "enabled": next })).await;
                                            if let Some(e) = failed(&r) { app.notify(Tone::Error, "Could not switch it", e); }
                                            lc.refresh();
                                        });
                                    } />
                                    <button type="button" class="lc-x" aria-label="Remove" title="Remove" on:click=move |_| {
                                        let (id, f) = (id.get_value(), file.get_value());
                                        spawn_local(async move {
                                            let r = call("remove_content", json!({ "id": id, "file": f })).await;
                                            if let Some(e) = failed(&r) { app.notify(Tone::Error, "Could not remove it", e); }
                                            lc.refresh();
                                        });
                                    }>"✕"</button>
                                </li>
                            }
                        } />
                    </ul>
                </section>
            </Show>
        }
    };
    let empty = Memo::new(move |_| inst.with(|i| i.content.is_empty()));
    view! {
        <div class="lc-content">
            <div class="lc-actions">
                <button type="button" class="pill" disabled=move || busy.get() on:click=move |_| lc.go(Nav::Browse(Some(id.get_value())))>"Add mods, packs, shaders"</button>
                <button type="button" class="pill" disabled=move || checking.get() || empty.get() on:click=check>{move || if checking.get() { "Checking…" } else { "Check for updates" }}</button>
                <button type="button" class="pill" on:click=move |_| { let id = id.get_value(); spawn_local(async move { let _ = call("open_folder", json!({ "id": id, "what": "mods" })).await; }); }>"Open folder"</button>
            </div>
            <Show when=move || empty.get()>
                <p class="lc-note">"Nothing added yet. Mods need a mod loader (Fabric, Quilt, Forge or NeoForge)."</p>
            </Show>
            {section("mod", "Mods")}
            {section("resourcepack", "Resource packs")}
            {section("shader", "Shaders")}
        </div>
    }
}

#[component]
fn LogTab(id: StoredValue<String>) -> impl IntoView {
    let lc = use_lc();
    let area = NodeRef::<leptos::html::Div>::new();
    // A game started before this screen opened: ask for what it has said so far.
    spawn_local(async move {
        let id = id.get_value();
        if lc.logs.with_untracked(|l| l.get(&id).is_none_or(Vec::is_empty)) {
            let reply = call("get_log", json!({ "id": id })).await;
            let lines: Vec<String> = reply["lines"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect();
            if !lines.is_empty() {
                lc.logs.try_update(|l| { l.entry(id).or_insert(lines); });
            }
        }
    });
    let lines = Memo::new(move |_| id.with_value(|id| lc.logs.with(|l| l.get(id).cloned().unwrap_or_default())));
    Effect::new(move |_| {
        lines.track();
        if let Some(el) = area.get() {
            // After the new lines are drawn.
            set_timeout(move || el.set_scroll_top(el.scroll_height()), std::time::Duration::from_millis(0));
        }
    });
    view! {
        <div class="lc-log custom-scrollbar" node_ref=area>
            <Show when=move || lines.with(Vec::is_empty)>
                <p class="lc-note">"The game's messages show here while it runs."</p>
            </Show>
            {move || lines.get().into_iter().map(|l| {
                let class = if l.contains("ERROR") || l.contains("Exception") || l.contains("FATAL") { "is-error" } else if l.contains("WARN") { "is-warning" } else { "" };
                view! { <div class=class>{l}</div> }
            }).collect_view()}
        </div>
    }
}

#[component]
fn SettingsTab(id: StoredValue<String>, inst: Memo<Inst>) -> impl IntoView {
    let lc = use_lc();
    let app = use_app();
    let confirm = RwSignal::new(false);
    let ram = RwSignal::new(inst.with_untracked(|i| i.ram_mb.unwrap_or(4096)));
    let field = move |label: &'static str, key: &'static str, value: Memo<String>, hint: &'static str| view! {
        <label class="lc-field">
            <span>{label}</span>
            <input type="text" placeholder=hint prop:value=move || value.get()
                on:change=move |e| save(id.get_value(), json!({ key: event_target_value(&e) })) />
        </label>
    };
    let number = move |label: &'static str, key: &'static str, value: Memo<String>| view! {
        <label class="lc-field is-small">
            <span>{label}</span>
            <input type="number" min="320" placeholder="Auto" prop:value=move || value.get()
                on:change=move |e| {
                    let text = event_target_value(&e);
                    save(id.get_value(), json!({ key: text.trim().parse::<u64>().ok() }));
                } />
        </label>
    };
    let busy = Memo::new(move |_| id.with_value(|id| lc.phase(id)) != Phase::Idle);
    view! {
        <div class="lc-settings">
            {field("Name", "name", Memo::new(move |_| inst.with(|i| i.name.clone())), "Instance name")}
            <label class="lc-field">
                <span>"Memory"<em>{move || format!("{:.1} GB", ram.get() as f64 / 1024.0)}</em></span>
                <input type="range" min="1024" max="16384" step="512" prop:value=move || ram.get().to_string()
                    on:input=move |e| ram.set(event_target_value(&e).parse().unwrap_or(4096))
                    on:change=move |_| save(id.get_value(), json!({ "ramMb": ram.get_untracked() })) />
            </label>
            {field("Java", "javaPath", Memo::new(move |_| inst.with(|i| i.java_path.clone().unwrap_or_default())), "Automatic: the right Java is chosen for you")}
            {field("Java options", "jvmArgs", Memo::new(move |_| inst.with(|i| i.jvm_args.clone())), "e.g. -XX:+UseZGC")}
            <div class="lc-pair">
                {number("Window width", "width", Memo::new(move |_| inst.with(|i| i.width.map(|w| w.to_string()).unwrap_or_default())))}
                {number("Window height", "height", Memo::new(move |_| inst.with(|i| i.height.map(|w| w.to_string()).unwrap_or_default())))}
            </div>
            <div class="lc-actions">
                <button type="button" class="pill" disabled=move || busy.get() on:click=move |_| {
                    let id = id.get_value();
                    spawn_local(async move {
                        let r = call("install_instance", json!({ "id": id })).await;
                        match failed(&r) { Some(e) => app.notify(Tone::Error, "Could not check", e), None => app.notify(Tone::Info, "Checking every file", "Damaged ones are downloaded again.") }
                    });
                }>"Check files"</button>
                <button type="button" class="pill" disabled=move || busy.get() on:click=move |_| {
                    let id = id.get_value();
                    spawn_local(async move {
                        let r = call("duplicate_instance", json!({ "id": id })).await;
                        match failed(&r) { Some(e) => app.notify(Tone::Error, "Could not copy", e), None => { lc.refresh(); lc.go(Nav::Library); } }
                    });
                }>"Make a copy"</button>
                <button type="button" class="pill is-quiet" disabled=move || busy.get() on:click=move |_| confirm.set(true)>"Delete"</button>
            </div>
            <Show when=move || confirm.get()>
                <div class="lc-confirm">
                    <p>"Delete this instance and its worlds? This cannot be undone."</p>
                    <button type="button" class="pill is-danger" on:click=move |_| {
                        let id = id.get_value();
                        spawn_local(async move {
                            let r = call("delete_instance", json!({ "id": id })).await;
                            match failed(&r) { Some(e) => app.notify(Tone::Error, "Could not delete", e), None => { lc.refresh(); lc.go(Nav::Library); } }
                        });
                    }>"Delete"</button>
                    <button type="button" class="pill" on:click=move |_| confirm.set(false)>"Keep it"</button>
                </div>
            </Show>
        </div>
    }
}

#[component]
pub fn InstancePage(id: String) -> impl IntoView {
    let lc = use_lc();
    let id = StoredValue::new(id);
    let tab = RwSignal::new(Tab::Content);
    let found = Memo::new(move |_| id.with_value(|id| lc.inst(id)));
    let inst = Memo::new(move |previous: Option<&Inst>| found.get().or_else(|| previous.cloned()).unwrap_or_default());
    let phase = Memo::new(move |_| id.with_value(|id| lc.phase(id)));
    // A running game opens on its log.
    Effect::new(move |previous: Option<Phase>| {
        let now = phase.get();
        if previous != Some(Phase::Running) && now == Phase::Running {
            tab.set(Tab::Log);
        }
        now
    });
    let status = move || match phase.get() {
        Phase::Running => "Playing now".to_string(),
        Phase::Busy => id.with_value(|id| lc.run(id)).message,
        Phase::Idle => inst.with(|i| playtime(i.playtime_secs)),
    };
    view! {
        <div class="lc-instance">
            <header class="lc-banner">
                <button type="button" class="lc-back" on:click=move |_| lc.go(Nav::Library)>"‹ Library"</button>
                <div class="lc-banner-main">
                    <span class="lc-hero" class:is-running=move || phase.get() == Phase::Running data-tilt="7">{move || block(&inst.get())}</span>
                    <div class="lc-banner-text">
                        <p class="lc-status" class:is-running=move || phase.get() == Phase::Running class:is-busy=move || phase.get() == Phase::Busy><i></i>{status}</p>
                        <h1>{move || inst.with(|i| i.name.clone())}</h1>
                        <p class="lc-meta">{move || inst.with(kind_of)}</p>
                    </div>
                </div>
                <div class="lc-banner-actions"><PlayButton id=id.get_value() big=true /></div>
            </header>
            <Progress id=id />
            <nav class="lc-subtabs" aria-label="Instance">
                {[(Tab::Content, "Content"), (Tab::Log, "Log"), (Tab::Settings, "Settings")].map(|(t, label)| view! {
                    <button type="button" aria-pressed=move || (tab.get() == t).to_string() on:click=move |_| tab.set(t)>{label}</button>
                })}
            </nav>
            <div class="lc-body custom-scrollbar">
                {move || match tab.get() {
                    Tab::Content => view! { <ContentTab id=id inst=inst /> }.into_any(),
                    Tab::Log => view! { <LogTab id=id /> }.into_any(),
                    Tab::Settings => view! { <SettingsTab id=id inst=inst /> }.into_any(),
                }}
            </div>
        </div>
    }
}
