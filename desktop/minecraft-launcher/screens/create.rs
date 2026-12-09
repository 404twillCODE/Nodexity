//! New instance: a name, a mod loader, a version. Or import a modpack file.
use super::{call, failed, use_lc, Nav};
use crate::{api, state::{use_app, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::json;

const LOADERS: [(&str, &str, &str); 5] = [
    ("vanilla", "Vanilla", "Plain Minecraft"),
    ("fabric", "Fabric", "Light, quick to update"),
    ("quilt", "Quilt", "Runs Fabric mods too"),
    ("neoforge", "NeoForge", "Big mods and packs"),
    ("forge", "Forge", "The long-time classic"),
];

#[component]
pub fn Create() -> impl IntoView {
    let lc = use_lc();
    let app = use_app();
    let name = RwSignal::new(String::new());
    let loader = RwSignal::new("vanilla");
    let snapshots = RwSignal::new(false);
    let games = RwSignal::new(Vec::<String>::new());
    let game = RwSignal::new(String::new());
    let supported = RwSignal::new(None::<Vec<String>>);
    let loader_versions = RwSignal::new(Vec::<String>::new());
    let loader_version = RwSignal::new(String::new());
    let looking = RwSignal::new(false);
    let working = RwSignal::new(false);
    let problem = RwSignal::new(None::<String>);

    // The game versions, again when snapshots are asked for or not.
    Effect::new(move |_| {
        let with_snapshots = snapshots.get();
        spawn_local(async move {
            let reply = call("game_versions", json!({ "snapshots": with_snapshots })).await;
            if let Some(e) = failed(&reply) {
                problem.try_set(Some(e));
                return;
            }
            let list: Vec<String> = reply["versions"].as_array().into_iter().flatten().filter_map(|v| v["id"].as_str().map(String::from)).collect();
            let latest = reply["latest"].as_str().unwrap_or("").to_string();
            games.try_set(list.clone());
            if game.get_untracked().is_empty() || !list.contains(&game.get_untracked()) {
                game.try_set(if list.contains(&latest) { latest } else { list.first().cloned().unwrap_or_default() });
            }
        });
    });
    // Forge and NeoForge only exist for some games.
    Effect::new(move |_| {
        let l = loader.get();
        supported.set(None);
        if matches!(l, "forge" | "neoforge") {
            spawn_local(async move {
                let reply = call("loader_games", json!({ "loader": l })).await;
                let list: Option<Vec<String>> = serde_json::from_value(reply["games"].clone()).ok();
                if loader.get_untracked() == l {
                    supported.try_set(list);
                }
            });
        }
    });
    // The loader's own versions for the chosen game.
    Effect::new(move |_| {
        let (l, g) = (loader.get(), game.get());
        loader_versions.set(Vec::new());
        loader_version.set(String::new());
        if l == "vanilla" || g.is_empty() {
            return;
        }
        looking.set(true);
        spawn_local(async move {
            let reply = call("loader_versions", json!({ "loader": l, "mcVersion": g })).await;
            if loader.get_untracked() != l || game.get_untracked() != g {
                return;
            }
            looking.try_set(false);
            let list: Vec<String> = serde_json::from_value(reply["versions"].clone()).unwrap_or_default();
            loader_version.try_set(list.first().cloned().unwrap_or_default());
            loader_versions.try_set(list);
        });
    });
    let shown_games = Memo::new(move |_| {
        let all = games.get();
        match (loader.get(), supported.get()) {
            (l, Some(ok)) if matches!(l, "forge" | "neoforge") => all.into_iter().filter(|g| ok.contains(g)).collect(),
            _ => all,
        }
    });
    // Keeps the choice valid when the loader limits the games.
    Effect::new(move |_| {
        let list = shown_games.get();
        if !list.is_empty() && !list.contains(&game.get_untracked()) {
            game.set(list[0].clone());
        }
    });
    let missing = Memo::new(move |_| loader.get() != "vanilla" && !looking.get() && !game.with(String::is_empty) && loader_versions.with(Vec::is_empty));
    let ready = Memo::new(move |_| !name.with(|n| n.trim().is_empty()) && !game.with(String::is_empty) && !working.get() && !missing.get() && !looking.get());
    let create = move || {
        if !ready.get_untracked() {
            return;
        }
        working.set(true);
        spawn_local(async move {
            let reply = call("create_instance", json!({
                "name": name.get_untracked(), "mcVersion": game.get_untracked(), "loader": loader.get_untracked(), "loaderVersion": loader_version.get_untracked(),
            })).await;
            working.try_set(false);
            match failed(&reply) {
                Some(e) => app.notify(Tone::Error, "Could not create it", e),
                None => {
                    lc.refresh();
                    lc.go(Nav::Instance(reply["id"].as_str().unwrap_or("").to_string()));
                }
            }
        });
    };
    let import = move |_| spawn_local(async move {
        let picked = api::reply("launcher_pick_pack", json!({})).await;
        let Some(path) = picked["path"].as_str().filter(|_| picked["success"] == true).map(String::from) else { return };
        let reply = call("import_modpack", json!({ "path": path })).await;
        match failed(&reply) {
            Some(e) => app.notify(Tone::Error, "Could not import it", e),
            None => {
                lc.refresh();
                lc.go(Nav::Instance(reply["id"].as_str().unwrap_or("").to_string()));
            }
        }
    });
    view! {
        <div class="home lc-create custom-scrollbar">
            <div class="home-head">
                <div>
                    <h1>"New instance"</h1>
                    <p class="home-count"><i></i>"Its own game folder, mods and settings"</p>
                </div>
                <div class="home-tools">
                    <button type="button" class="pill" on:click=import>"Import a .mrpack"</button>
                </div>
            </div>
            <div class="lc-form">
                <label class="lc-field">
                    <span>"Name"</span>
                    <input type="text" placeholder="My survival world" maxlength="60" autofocus=true prop:value=move || name.get()
                        on:input=move |e| name.set(event_target_value(&e))
                        on:keydown=move |e| if e.key() == "Enter" { create() } />
                </label>
                <div class="lc-loaders" role="radiogroup" aria-label="Mod loader">
                    {LOADERS.map(|(id, label, hint)| view! {
                        <button type="button" role="radio" class="lc-loader" aria-checked=move || (loader.get() == id).to_string() style=format!("--i: {}", LOADERS.iter().position(|l| l.0 == id).unwrap_or(0))
                            on:click=move |_| loader.set(id)>
                            {super::art::loader_block(id, LOADERS.iter().position(|l| l.0 == id).unwrap_or(0))}
                            <strong>{label}</strong>
                            <small>{hint}</small>
                        </button>
                    })}
                </div>
                <div class="lc-pair">
                    <label class="lc-field">
                        <span>"Minecraft"<button type="button" class="lc-inline" on:click=move |_| snapshots.update(|s| *s = !*s)>{move || if snapshots.get() { "hide snapshots" } else { "show snapshots" }}</button></span>
                        <select prop:value=move || game.get() on:change=move |e| game.set(event_target_value(&e))>
                            {move || shown_games.get().into_iter().map(|g| { let (sel, label) = (g.clone(), g.clone()); view! { <option value=g selected=move || game.with(|c| *c == sel)>{label}</option> } }).collect_view()}
                        </select>
                    </label>
                    <Show when=move || loader.get() != "vanilla">
                        <label class="lc-field">
                            <span>{move || super::loader_label(loader.get())}</span>
                            <select prop:value=move || loader_version.get() on:change=move |e| loader_version.set(event_target_value(&e))>
                                {move || loader_versions.get().into_iter().take(40).map(|v| { let (sel, label) = (v.clone(), v.clone()); view! { <option value=v selected=move || loader_version.with(|c| *c == sel)>{label}</option> } }).collect_view()}
                            </select>
                        </label>
                    </Show>
                </div>
                <Show when=move || missing.get()>
                    <p class="lc-note is-error">{move || format!("{} has no version for Minecraft {}. Choose another version.", super::loader_label(loader.get()), game.get())}</p>
                </Show>
                {move || problem.get().map(|e| view! { <p class="lc-note is-error">{e}</p> })}
                <div class="lc-actions">
                    <button type="button" class="pill is-go is-big" disabled=move || !ready.get() on:click=move |_| create()>{move || if working.get() { "Creating…" } else { "Create" }}</button>
                    <button type="button" class="pill" on:click=move |_| lc.go(Nav::Library)>"Cancel"</button>
                </div>
            </div>
        </div>
    }
}
