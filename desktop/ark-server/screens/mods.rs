//! Mods: Steam Workshop ids for Evolved, CurseForge ids for Ascended.
use super::api::{rpc, copy_text};
use super::model::Ark;
use leptos::{prelude::*, task::spawn_local};
use serde_json::json;

#[component]
pub fn Mods(id: String) -> impl IntoView {
    let ark = expect_context::<Ark>();
    let id = StoredValue::new(id);
    let me = move || id.with_value(|id| ark.server(id)).unwrap_or_default();
    let locked = move || matches!(me().status.as_str(), "running" | "starting" | "stopping" | "installing");
    let paste = RwSignal::new(String::new());
    let asa = move || me().launch.game == "asa";
    let save = move |list: Vec<String>| ark.act("update", json!({ "id": id.get_value(), "mods": list }), None);
    let add = move || {
        let text = paste.get_untracked();
        if text.trim().is_empty() { return; }
        let idv = id.get_value();
        let mut list = me().launch.mods;
        spawn_local(async move {
            match rpc("mods_parse", json!({ "text": text })).await {
                Ok(v) => {
                    let found: Vec<String> = v["ids"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_str().map(String::from)).collect();
                    if found.is_empty() { ark.say("No mod numbers found in that. Paste ids or links.", true); return; }
                    let before = list.len();
                    for f in found { if !list.contains(&f) { list.push(f); } }
                    let added = list.len() - before;
                    let _ = paste.try_set(String::new());
                    ark.act("update", json!({ "id": idv, "mods": list }), None);
                    ark.say(format!("Added {added} mod{}", if added == 1 { "" } else { "s" }), false);
                }
                Err(e) => ark.say(e, true),
            }
        });
    };
    let mv = move |i: usize, by: i32| {
        let mut list = me().launch.mods;
        let j = i as i32 + by;
        if j < 0 || j as usize >= list.len() { return; }
        list.swap(i, j as usize);
        save(list);
    };
    let remove = move |i: usize| { let mut list = me().launch.mods; if i < list.len() { list.remove(i); save(list); } };
    view! {
        <div class="ark-settings custom-scrollbar">
            <section class="ark-card">
                <h2>"Mods"</h2>
                <p class="hint">{move || if asa() {
                    "Ascended gets its mods from CurseForge. Paste the mod's project number. The server downloads them when it starts."
                } else {
                    "Evolved gets its mods from the Steam Workshop. Paste a mod's number or its page link. The server downloads them when it starts."
                }}</p>
                <Show when=move || locked()><div class="create-note">"Stop the server to change mods."</div></Show>
                <textarea class="ark-text" rows="3" spellcheck="false" placeholder="731604991, 889745138 or a link" disabled=locked
                    prop:value=move || paste.get() on:input=move |e| paste.set(event_target_value(&e))></textarea>
                <div class="ark-actions">
                    <button class="pill is-go" disabled=locked on:click=move |_| add()>"Add"</button>
                    <button class="pill" on:click=move |_| copy_text(if asa() { "https://www.curseforge.com/ark-survival-ascended/mods" } else { "https://steamcommunity.com/app/346110/workshop/" })>
                        {move || if asa() { "Copy CurseForge link" } else { "Copy Workshop link" }}</button>
                </div>
            </section>
            <section class="ark-card">
                <h2>{move || format!("In this server ({})", me().launch.mods.len())}</h2>
                <Show when=move || me().launch.mods.is_empty()><p class="hint">"No mods. The first one in the list loads first."</p></Show>
                <ol class="ark-mods">
                    {move || me().launch.mods.into_iter().enumerate().map(|(i, m)| {
                        let copy = m.clone();
                        view! {
                            <li>
                                <code>{m}</code>
                                <span class="ark-row-actions">
                                    <button type="button" title="Move up" disabled=locked on:click=move |_| mv(i, -1)>"↑"</button>
                                    <button type="button" title="Move down" disabled=locked on:click=move |_| mv(i, 1)>"↓"</button>
                                    <button type="button" title="Copy number" on:click=move |_| copy_text(&copy)>"Copy"</button>
                                    <button type="button" class="is-danger" disabled=locked on:click=move |_| remove(i)>"Remove"</button>
                                </span>
                            </li>
                        }
                    }).collect_view()}
                </ol>
            </section>
        </div>
    }
}
