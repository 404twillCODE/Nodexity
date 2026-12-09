//! One instance: a big name over the world, Play, and three tabs: what is installed, the game's log,
//! and its settings.
use super::{block, call, failed, kind_of, lc_copy, library::PlayButton, percent, playtime, use_lc, Inst, Item, Lc, Nav, Phase};
use crate::{parts::ToggleSwitch, state::{use_app, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Content,
    Worlds,
    Log,
    Settings,
}

fn save(lc: Lc, id: String, changes: Value) {
    let app = lc.app;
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

/// Height of one row of the file list, with its gap. The list draws only the rows in view.
const ROW: f64 = 60.0;

fn kind_rank(kind: &str) -> u8 {
    match kind { "mod" => 0, "resourcepack" => 1, _ => 2 }
}

fn ago(secs: u64) -> String {
    let now = (js_sys::Date::now() / 1000.0) as u64;
    match now.saturating_sub(secs) {
        s if s < 3600 => "just now".into(),
        s if s < 86_400 => format!("{} h ago", s / 3600),
        s if s < 86_400 * 60 => format!("{} days ago", s / 86_400),
        s => format!("{} months ago", s / (86_400 * 30)),
    }
}

fn size_text(bytes: u64) -> String {
    match bytes {
        b if b >= 1 << 30 => format!("{:.1} GB", b as f64 / (1u64 << 30) as f64),
        b if b >= 1 << 20 => format!("{:.0} MB", b as f64 / (1u64 << 20) as f64),
        b => format!("{} KB", (b / 1024).max(1)),
    }
}

#[component]
fn ContentTab(id: StoredValue<String>, inst: Memo<Inst>) -> impl IntoView {
    let lc = use_lc();
    let app = use_app();
    let all = RwSignal::new(Vec::<Item>::new());
    let loaded = RwSignal::new(false);
    let updates = RwSignal::new(Vec::<String>::new());
    let checking = RwSignal::new(false);
    let naming = RwSignal::new(false);
    let filter = RwSignal::new(String::new());
    let only = RwSignal::new("");
    let top = RwSignal::new(0.0f64);
    // How tall the list is on screen, so any window size gets enough rows.
    let view_h = RwSignal::new(900.0f64);
    let area = NodeRef::<leptos::html::Div>::new();
    let busy = Memo::new(move |_| id.with_value(|id| lc.phase(id)) != Phase::Idle);
    let reload = move || spawn_local(async move {
        let reply = call("content", json!({ "id": id.get_value() })).await;
        if let Ok(list) = serde_json::from_value::<Vec<Item>>(reply["content"].clone()) {
            all.try_set(list);
        }
        loaded.try_set(true);
    });
    Effect::new(move |_| {
        // Once drawn, measure it.
        all.track();
        set_timeout(move || { if let Some(el) = area.get_untracked() { view_h.set(f64::from(el.client_height()).max(300.0)); } }, std::time::Duration::from_millis(50));
    });
    // The list is read from the folders, so it also shows files that were dropped in by hand.
    Effect::new(move |_| {
        inst.track();
        reload();
    });
    let shown = Memo::new(move |_| {
        let (word, kind) = (filter.get().to_lowercase(), only.get());
        let mut list: Vec<Item> = all.with(|a| a.iter()
            .filter(|c| (kind.is_empty() || c.kind == kind) && (word.is_empty() || c.title.to_lowercase().contains(&word) || c.file.to_lowercase().contains(&word)))
            .cloned().collect());
        list.sort_by(|a, b| kind_rank(&a.kind).cmp(&kind_rank(&b.kind)).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())));
        list
    });
    let window = Memo::new(move |_| {
        let n = shown.with(Vec::len);
        let start = ((top.get() / ROW) as usize).saturating_sub(4).min(n);
        (start, (start + (view_h.get() / ROW).ceil() as usize + 8).min(n), n)
    });
    let rows = move || {
        let (start, end, _) = window.get();
        shown.with(|l| l[start..end].to_vec())
    };
    let untracked = Memo::new(move |_| all.with(|a| a.iter().filter(|c| c.untracked).count()));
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
            match files.len() {
                0 => app.notify(Tone::Success, "Everything is up to date", ""),
                n => app.notify(Tone::Info, format!("{n} can be updated"), "Use Update next to each one."),
            }
            updates.try_set(files);
        });
    };
    let name_them = move |_| {
        naming.set(true);
        spawn_local(async move {
            let reply = call("identify_content", json!({ "id": id.get_value() })).await;
            naming.try_set(false);
            match failed(&reply) {
                Some(e) => app.notify(Tone::Error, "Could not look them up", e),
                None => {
                    let n = reply["found"].as_u64().unwrap_or(0);
                    app.notify(if n > 0 { Tone::Success } else { Tone::Info }, if n > 0 { format!("Found {n} on Modrinth") } else { "None of them are on Modrinth".to_string() }, "");
                    reload();
                }
            }
        });
    };
    let row = move |c: Item| {
        let file = StoredValue::new(c.file.clone());
        let kind = StoredValue::new(c.kind.clone());
        let on = Signal::derive(move || !file.with_value(|f| f.ends_with(".disabled")));
        let has_update = move || updates.with(|u| file.with_value(|f| u.contains(f)));
        let sub = if c.untracked { format!("{} · added by hand", c.file.trim_end_matches(".disabled")) }
            else if c.version_number.is_empty() { c.file.trim_end_matches(".disabled").to_string() }
            else { c.version_number.clone() };
        view! {
            <li class:is-off=move || !on.get()>
                <div>
                    <strong>{c.title.clone()}</strong>
                    <small>{sub}{c.dependency.then_some(" · needed by another")}</small>
                </div>
                <em class="lc-tag">{match c.kind.as_str() { "mod" => "Mod", "resourcepack" => "Pack", _ => "Shader" }}</em>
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
                    let (id, f, k) = (id.get_value(), file.get_value(), kind.get_value());
                    spawn_local(async move {
                        let r = call("set_content_enabled", json!({ "id": id, "file": f, "kind": k, "enabled": next })).await;
                        if let Some(e) = failed(&r) { app.notify(Tone::Error, "Could not switch it", e); }
                        lc.refresh();
                        reload();
                    });
                } />
                <button type="button" class="lc-x" aria-label="Remove" title="Remove" on:click=move |_| {
                    let (id, f, k) = (id.get_value(), file.get_value(), kind.get_value());
                    spawn_local(async move {
                        let r = call("remove_content", json!({ "id": id, "file": f, "kind": k })).await;
                        if let Some(e) = failed(&r) { app.notify(Tone::Error, "Could not remove it", e); }
                        lc.refresh();
                        reload();
                    });
                }>"✕"</button>
            </li>
        }
    };
    view! {
        <div class="lc-content">
            <div class="lc-actions">
                <button type="button" class="pill" disabled=move || busy.get() on:click=move |_| lc.go(Nav::Browse(Some(id.get_value())))>"Add mods, packs, shaders"</button>
                <button type="button" class="pill" disabled=move || checking.get() || all.with(Vec::is_empty) on:click=check>{move || if checking.get() { "Checking…" } else { "Check for updates" }}</button>
                <Show when=move || { untracked.get() > 0 }>
                    <button type="button" class="pill" disabled=move || naming.get() on:click=name_them>{move || if naming.get() { "Looking…" } else { "Find them on Modrinth" }}</button>
                </Show>
                <button type="button" class="pill" on:click=move |_| { let id = id.get_value(); spawn_local(async move { let _ = call("open_folder", json!({ "id": id, "what": "mods" })).await; }); }>"Open folder"</button>
            </div>
            <Show when=move || { all.with(Vec::len) > 6 }>
                <div class="lc-filter">
                    <input type="search" aria-label="Filter the list" placeholder="Filter…" prop:value=move || filter.get() on:input=move |e| { filter.set(event_target_value(&e)); top.set(0.0); if let Some(el) = area.get_untracked() { el.set_scroll_top(0); } } />
                    {[("", "All"), ("mod", "Mods"), ("resourcepack", "Packs"), ("shader", "Shaders")].map(|(k, label)| view! {
                        <button type="button" class="chip" aria-pressed=move || (only.get() == k).to_string() on:click=move |_| { only.set(k); top.set(0.0); if let Some(el) = area.get_untracked() { el.set_scroll_top(0); } }>{label}</button>
                    })}
                    <span class="lc-count">{move || format!("{} of {}", shown.with(Vec::len), all.with(Vec::len))}</span>
                </div>
            </Show>
            <Show when=move || loaded.get() && all.with(Vec::is_empty)>
                <p class="lc-note">"Nothing added yet. Mods need a mod loader (Fabric, Quilt, Forge or NeoForge)."</p>
            </Show>
            <Show when=move || !all.with(Vec::is_empty) && shown.with(Vec::is_empty)>
                <p class="lc-note">"Nothing matches that."</p>
            </Show>
            <div class="lc-vlist custom-scrollbar" node_ref=area on:scroll=move |_| { if let Some(el) = area.get_untracked() { top.set(f64::from(el.scroll_top())); view_h.set(f64::from(el.client_height())); } }>
                <ul style=move || { let (s, e, n) = window.get(); format!("padding-top: {}px; padding-bottom: {}px", s as f64 * ROW, (n - e) as f64 * ROW) }>
                    <For each=rows key=|c| format!("{}/{}", c.kind, c.file) children=row />
                </ul>
            </div>
        </div>
    }
}

#[component]
fn WorldsTab(id: StoredValue<String>) -> impl IntoView {
    let lc = use_lc();
    let app = use_app();
    let worlds = RwSignal::new(Vec::<Value>::new());
    let loaded = RwSignal::new(false);
    let sure = RwSignal::new(None::<String>);
    let busy = Memo::new(move |_| id.with_value(|id| lc.phase(id)) != Phase::Idle);
    let reload = move || spawn_local(async move {
        let reply = call("worlds", json!({ "id": id.get_value() })).await;
        worlds.try_set(reply["worlds"].as_array().cloned().unwrap_or_default());
        loaded.try_set(true);
    });
    reload();
    view! {
        <div class="lc-content">
            <div class="lc-actions">
                <button type="button" class="pill" on:click=move |_| { let id = id.get_value(); spawn_local(async move { let _ = call("open_folder", json!({ "id": id, "what": "saves" })).await; }); }>"Open saves folder"</button>
                <button type="button" class="pill" on:click=move |_| reload()>"Refresh"</button>
            </div>
            <Show when=move || loaded.get() && worlds.with(Vec::is_empty)>
                <p class="lc-note">"No worlds yet. They appear here after you play."</p>
            </Show>
            <ul class="lc-worldlist">
                <For each=move || worlds.get() key=|w| w["name"].as_str().unwrap_or("").to_string() children=move |w: Value| {
                    let name = StoredValue::new(w["name"].as_str().unwrap_or("").to_string());
                    view! {
                        <li>
                            <div>
                                <strong>{name.get_value()}</strong>
                                <small>{format!("{} · played {}", size_text(w["size"].as_u64().unwrap_or(0)), ago(w["modified"].as_u64().unwrap_or(0)))}</small>
                            </div>
                            <Show when=move || sure.with(|s| s.as_deref() == Some(name.get_value().as_str())) fallback=move || view! {
                                <button type="button" class="pill is-quiet" disabled=move || busy.get() on:click=move |_| sure.set(Some(name.get_value()))>"Delete"</button>
                            }>
                                <button type="button" class="pill is-danger" on:click=move |_| {
                                    sure.set(None);
                                    spawn_local(async move {
                                        let r = call("delete_world", json!({ "id": id.get_value(), "name": name.get_value() })).await;
                                        match failed(&r) { Some(e) => app.notify(Tone::Error, "Could not delete it", e), None => app.notify(Tone::Success, "World deleted", "") }
                                        reload();
                                    });
                                }>"Delete for good"</button>
                                <button type="button" class="pill" on:click=move |_| sure.set(None)>"Keep"</button>
                            </Show>
                        </li>
                    }
                } />
            </ul>
        </div>
    }
}

#[component]
fn LogTab(id: StoredValue<String>) -> impl IntoView {
    let lc = use_lc();
    let app = use_app();
    let area = NodeRef::<leptos::html::Div>::new();
    // A game started before this screen opened: ask for what it has said so far.
    spawn_local(async move {
        let id = id.get_value();
        if lc.logs.with_untracked(|l| l.get(&id).is_none_or(Vec::is_empty)) {
            let reply = call("get_log", json!({ "id": id })).await;
            let lines: Vec<String> = reply["lines"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect();
            if !lines.is_empty() {
                let start = lc.seq.get_value();
                lc.seq.set_value(start + lines.len() as u64);
                lc.logs.try_update(|l| { l.entry(id).or_insert_with(|| lines.into_iter().enumerate().map(|(n, t)| (start + n as u64 + 1, t)).collect()); });
            }
        }
    });
    // Only the newest lines are drawn; Copy takes all that are kept.
    let lines = Memo::new(move |_| id.with_value(|id| lc.logs.with(|l| l.get(id).map(|v| v[v.len().saturating_sub(300)..].to_vec()).unwrap_or_default())));
    let stuck = StoredValue::new(true);
    Effect::new(move |_| {
        lines.track();
        if let Some(el) = area.get() {
            if stuck.get_value() {
                // After the new lines are drawn.
                set_timeout(move || el.set_scroll_top(el.scroll_height()), std::time::Duration::from_millis(0));
            }
        }
    });
    let copy = move |_| {
        let text = id.with_value(|id| lc.logs.with_untracked(|l| l.get(id).map(|v| v.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("\n")).unwrap_or_default()));
        if text.is_empty() {
            app.notify(Tone::Info, "Nothing to copy yet", "");
        } else {
            spawn_local(async move {
                if lc_copy(&text).await.as_bool().unwrap_or(false) {
                    app.notify(Tone::Success, "Log copied", "");
                } else {
                    app.notify(Tone::Error, "Could not copy", "Select the text and copy it by hand.");
                }
            });
        }
    };
    view! {
        <div class="lc-content">
            <div class="lc-actions">
                <button type="button" class="pill" on:click=copy>"Copy log"</button>
                <button type="button" class="pill" on:click=move |_| { id.with_value(|id| lc.logs.update(|l| { l.remove(id); })); }>"Clear"</button>
                <button type="button" class="pill" on:click=move |_| { let id = id.get_value(); spawn_local(async move { let _ = call("open_folder", json!({ "id": id, "what": "logs" })).await; }); }>"Open logs folder"</button>
            </div>
            <div class="lc-log custom-scrollbar" node_ref=area tabindex="0" aria-label="Game log"
                on:scroll=move |_| { if let Some(el) = area.get_untracked() { stuck.set_value(el.scroll_top() + el.client_height() >= el.scroll_height() - 24); } }>
                <Show when=move || lines.with(Vec::is_empty)>
                    <p class="lc-note">"The game's messages show here while it runs."</p>
                </Show>
                <For each=move || lines.get() key=|(n, _)| *n children=|(_, l): (u64, String)| {
                    let class = if l.contains("ERROR") || l.contains("Exception") || l.contains("FATAL") { "is-error" } else if l.contains("WARN") { "is-warning" } else { "" };
                    view! { <div class=class>{l}</div> }
                } />
            </div>
        </div>
    }
}

#[component]
fn SettingsTab(id: StoredValue<String>, inst: Memo<Inst>) -> impl IntoView {
    let lc = use_lc();
    let app = use_app();
    let confirm = RwSignal::new(false);
    let pack_version = RwSignal::new("1.0.0".to_string());
    let ram = RwSignal::new(inst.with_untracked(|i| i.ram_mb.unwrap_or(4096)));
    let field = move |label: &'static str, key: &'static str, value: Memo<String>, hint: &'static str| view! {
        <label class="lc-field">
            <span>{label}</span>
            <input type="text" placeholder=hint prop:value=move || value.get()
                on:change=move |e| save(lc, id.get_value(), json!({ key: event_target_value(&e) })) />
        </label>
    };
    let number = move |label: &'static str, key: &'static str, value: Memo<String>| view! {
        <label class="lc-field is-small">
            <span>{label}</span>
            <input type="number" min="320" placeholder="Auto" prop:value=move || value.get()
                on:change=move |e| {
                    let text = event_target_value(&e);
                    save(lc, id.get_value(), json!({ key: text.trim().parse::<u64>().ok() }));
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
                    on:change=move |_| save(lc, id.get_value(), json!({ "ramMb": ram.get_untracked() })) />
            </label>
            {field("Java", "javaPath", Memo::new(move |_| inst.with(|i| i.java_path.clone().unwrap_or_default())), "Automatic: the right Java is chosen for you")}
            {field("Java options", "jvmArgs", Memo::new(move |_| inst.with(|i| i.jvm_args.clone())), "e.g. -XX:+UseZGC")}
            {field("Game arguments", "gameArgs", Memo::new(move |_| inst.with(|i| i.game_args.clone())), "e.g. --quickPlayMultiplayer play.example.com")}
            <div class="lc-pair">
                {number("Window width", "width", Memo::new(move |_| inst.with(|i| i.width.map(|w| w.to_string()).unwrap_or_default())))}
                {number("Window height", "height", Memo::new(move |_| inst.with(|i| i.height.map(|w| w.to_string()).unwrap_or_default())))}
            </div>
            <section class="lc-share">
                <h3>"Share this instance"</h3>
                <p class="lc-note">"Makes a .mrpack that Nodexity and the Modrinth app can import. Mods from Modrinth are listed by address; your own files and settings are bundled. Worlds are left out."</p>
                <div class="lc-actions">
                    <label class="lc-field is-small"><span>"Version"</span><input type="text" prop:value=move || pack_version.get() on:input=move |e| pack_version.set(event_target_value(&e)) /></label>
                    <button type="button" class="pill" disabled=move || busy.get() || lc.exporting.get().is_some() on:click=move |_| {
                        lc.exporting.set(Some(id.get_value()));
                        let (id, version) = (id.get_value(), pack_version.get_untracked());
                        spawn_local(async move {
                            let r = call("export_modpack", json!({ "id": id, "version": version })).await;
                            if let Some(e) = failed(&r) { lc.exporting.try_set(None); app.notify(Tone::Error, "Could not export", e); }
                        });
                    }>{move || if lc.exporting.get().is_some() { "Exporting…" } else { "Export as .mrpack" }}</button>
                    <button type="button" class="pill" on:click=move |_| { let id = id.get_value(); spawn_local(async move { let _ = call("open_folder", json!({ "id": id, "what": "exports" })).await; }); }>"Open exports folder"</button>
                </div>
            </section>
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
    // A modpack that came from Modrinth: is there a newer version?
    let newer = RwSignal::new(None::<(String, String)>);
    spawn_local(async move {
        let known = id.with_value(|id| lc.inst(id)).is_some_and(|i| i.pack_project.is_some());
        if !known {
            return;
        }
        let reply = call("check_pack_update", json!({ "id": id.get_value() })).await;
        if let (Some(v), Some(n)) = (reply["update"]["id"].as_str(), reply["update"]["versionNumber"].as_str()) {
            newer.try_set(Some((v.to_string(), n.to_string())));
        }
    });
    let problem = Memo::new(move |_| {
        let run = id.with_value(|id| lc.run(id));
        matches!(run.state.as_str(), "crashed" | "error").then_some((run.state == "crashed", run.message))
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
            {move || problem.get().map(|(crashed, message)| view! {
                <div class="lc-alert" role="alert">
                    <div>
                        <strong>{if crashed { "The game crashed" } else { "The game could not start" }}</strong>
                        <p>{message}</p>
                    </div>
                    <button type="button" class="pill" on:click=move |_| tab.set(Tab::Log)>"Show the log"</button>
                    {crashed.then(|| view! {
                        <button type="button" class="pill" on:click=move |_| { let id = id.get_value(); spawn_local(async move { let _ = call("open_folder", json!({ "id": id, "what": "crash-reports" })).await; }); }>"Crash reports"</button>
                    })}
                    <button type="button" class="lc-x" aria-label="Dismiss" on:click=move |_| { id.with_value(|id| lc.runs.update(|r| { r.remove(id); })); }>"✕"</button>
                </div>
            })}
            {move || newer.get().map(|(version, number)| view! {
                <div class="lc-alert is-info" role="status">
                    <div><strong>"A newer version of this pack is out"</strong><p>{format!("Version {number}. It is added as a new instance, so this one stays as it is.")}</p></div>
                    <button type="button" class="pill is-go" on:click=move |_| {
                        let v = version.clone();
                        newer.set(None);
                        spawn_local(async move { let _ = call("install_modpack", json!({ "versionId": v })).await; });
                    }>"Get it"</button>
                    <button type="button" class="lc-x" aria-label="Dismiss" on:click=move |_| newer.set(None)>"✕"</button>
                </div>
            })}
            <nav class="lc-subtabs" aria-label="Instance">
                {[(Tab::Content, "Content"), (Tab::Worlds, "Worlds"), (Tab::Log, "Log"), (Tab::Settings, "Settings")].map(|(t, label)| view! {
                    <button type="button" aria-pressed=move || (tab.get() == t).to_string() on:click=move |_| tab.set(t)>{label}</button>
                })}
            </nav>
            <div class="lc-body custom-scrollbar">
                {move || match tab.get() {
                    Tab::Content => view! { <ContentTab id=id inst=inst /> }.into_any(),
                    Tab::Worlds => view! { <WorldsTab id=id /> }.into_any(),
                    Tab::Log => view! { <LogTab id=id /> }.into_any(),
                    Tab::Settings => view! { <SettingsTab id=id inst=inst /> }.into_any(),
                }}
            </div>
        </div>
    }
}
