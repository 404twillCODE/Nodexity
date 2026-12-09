//! Backups: back up now, restore, delete.
use super::api::{rpc, bytes, copy_text, every};
use super::model::Ark;
use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
use serde_json::json;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Entry {
    file: String,
    when: String,
    label: String,
    size: u64,
}

#[component]
pub fn Backups(id: String) -> impl IntoView {
    let ark = expect_context::<Ark>();
    let id = StoredValue::new(id);
    let me = move || id.with_value(|id| ark.server(id)).unwrap_or_default();
    let items = RwSignal::new(Vec::<Entry>::new());
    let folder = RwSignal::new(String::new());
    let label = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let sure = RwSignal::new(None::<String>);
    let reload = move || {
        let Some(idv) = id.try_get_value() else { return };
        spawn_local(async move {
            if let Ok(v) = rpc("backups", json!({ "id": idv })).await {
                if let Ok(list) = serde_json::from_value::<Vec<Entry>>(v["items"].clone()) {
                    if items.try_with_untracked(|o| *o != list) == Some(true) { let _ = items.try_set(list); }
                }
                let _ = folder.try_set(v["folder"].as_str().unwrap_or("").to_string());
            }
        });
    };
    every(5000, move || async move { reload(); });
    let running = move || matches!(me().status.as_str(), "running" | "starting" | "stopping");
    let make = move || {
        busy.set(true);
        spawn_local(async move {
            let l = label.get_untracked();
            match rpc("backup_create", json!({ "id": id.get_value(), "label": l })).await {
                Ok(_) => { let _ = label.try_set(String::new()); ark.say("Backup saved", false); reload(); }
                Err(e) => ark.say(e, true),
            }
            let _ = busy.try_set(false);
        });
    };
    let restore = move |file: String| spawn_local(async move {
        match rpc("backup_restore", json!({ "id": id.get_value(), "file": file })).await {
            Ok(_) => { let _ = sure.try_set(None); ark.say("Restored. The world you had was saved as a backup first.", false); reload(); }
            Err(e) => ark.say(e, true),
        }
    });
    let delete = move |file: String| spawn_local(async move {
        match rpc("backup_delete", json!({ "id": id.get_value(), "file": file })).await {
            Ok(_) => reload(),
            Err(e) => ark.say(e, true),
        }
    });
    view! {
        <div class="ark-settings custom-scrollbar">
            <section class="ark-card">
                <h2>"Backups"</h2>
                <p class="hint">"Saves and settings, zipped. A backup runs by itself before every update, and before every restore."</p>
                <div class="ark-fields">
                    <label class="ark-field"><span>"Name (optional)"</span>
                        <input type="text" maxlength="30" placeholder="before the raid" prop:value=move || label.get() on:input=move |e| label.set(event_target_value(&e)) /></label>
                </div>
                <div class="ark-actions">
                    <button class="pill is-go" disabled=move || busy.get() on:click=move |_| make()>{move || if busy.get() { "Saving…" } else { "Back up now" }}</button>
                    <Show when=running><span class="hint">"The world is saved first, then copied."</span></Show>
                </div>
            </section>
            <section class="ark-card">
                <h2>{move || format!("Saved ({})", items.with(|i| i.len()))}</h2>
                <Show when=move || items.with(|i| i.is_empty())><p class="hint">"No backups yet."</p></Show>
                <ul class="ark-backups">
                    {move || items.get().into_iter().map(|b| {
                        let (f1, f2, f3) = (b.file.clone(), b.file.clone(), b.file.clone());
                        let asking = { let f = b.file.clone(); move || sure.with(|s| s.as_deref() == Some(f.as_str())) };
                        view! {
                            <li>
                                <span class="ark-when">{b.when.clone()}</span>
                                <span class="ark-label">{if b.label.is_empty() { "Manual".to_string() } else { b.label.replace('-', " ") }}</span>
                                <span class="hint">{bytes(b.size)}</span>
                                <span class="ark-row-actions">
                                    <Show when=asking.clone() fallback=move || { let f = f1.clone(); view! {
                                        <button type="button" disabled=running on:click=move |_| sure.set(Some(f.clone()))>"Restore"</button> } }>
                                        <button type="button" class="is-danger" on:click={ let f = f2.clone(); move |_| restore(f.clone()) }>"Replace the world"</button>
                                        <button type="button" on:click=move |_| sure.set(None)>"Keep it"</button>
                                    </Show>
                                    <button type="button" class="is-danger" on:click=move |_| delete(f3.clone())>"Delete"</button>
                                </span>
                            </li>
                        }
                    }).collect_view()}
                </ul>
                <div class="ark-actions"><button class="pill" on:click=move |_| copy_text(&folder.get_untracked())>"Copy folder path"</button></div>
                <p class="hint ark-line"><code>{move || folder.get()}</code></p>
            </section>
        </div>
    }
}
