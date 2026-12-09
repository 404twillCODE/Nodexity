//! Downloading Java from inside Nodexity: every version ticked unless the user unticks it.
use crate::{api, state::{use_app, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

fn used_by(major: u64) -> &'static str {
    match major {
        8 => "Minecraft 1.16 and older",
        17 => "Minecraft 1.17 to 1.20.4",
        21 => "Minecraft 1.20.5 to 1.21",
        _ => "Minecraft 26 and newer",
    }
}

fn megabytes(bytes: u64) -> u64 {
    bytes.div_ceil(1024 * 1024)
}

fn number(row: &Value, key: &str) -> u64 {
    row[key].as_u64().unwrap_or(0)
}

#[component]
pub fn JavaDownloads(#[prop(optional)] on_done: Option<Callback<()>>) -> impl IntoView {
    let app = use_app();
    // `None` while asking the publishers what there is.
    let rows = RwSignal::new(None::<Vec<Value>>);
    let skipped = RwSignal::new(HashSet::<u64>::new());
    let busy = RwSignal::new(false);
    let states = RwSignal::new(HashMap::<u64, String>::new());
    // A run started by an earlier copy of this screen, which was left while it downloaded.
    let elsewhere = RwSignal::new(false);
    let load = move || {
        spawn_local(async move {
            let found = api::call::<Value>("java_offers", json!({})).await.unwrap_or_default();
            elsewhere.try_set(found["busy"] == true);
            rows.try_set(Some(found["rows"].as_array().cloned().unwrap_or_default()));
        });
    };
    let running = move || busy.get() || elsewhere.get();
    load();
    api::listen("java-progress", move |p| {
        if p["all"] == true {
            if elsewhere.try_get_untracked() == Some(true) {
                app.check_java();
                load();
            }
            return;
        }
        let major = number(&p, "major");
        let text = if p["finished"] == true {
            p["error"].as_str().map_or_else(|| "Downloaded".to_string(), String::from)
        } else if number(&p, "done") >= number(&p, "total") {
            "Unpacking...".to_string()
        } else {
            format!("{} of {} MB", number(&p, "done") / (1024 * 1024), megabytes(number(&p, "total")))
        };
        states.try_update(|all| all.insert(major, text));
    });
    let chosen = Memo::new(move |_| {
        rows.with(|rows| {
            rows.iter().flatten()
                .filter(|r| r["installed"] != true && r["size"].is_u64() && !skipped.with(|s| s.contains(&number(r, "major"))))
                .map(|r| (number(r, "major"), number(r, "size")))
                .collect::<Vec<_>>()
        })
    });
    let download = move |_| {
        let majors: Vec<u64> = chosen.get_untracked().into_iter().map(|c| c.0).collect();
        busy.set(true);
        states.update(|s| s.clear());
        spawn_local(async move {
            let result = api::reply("install_javas", json!({ "majors": majors })).await;
            if result["success"] == true {
                app.notify(Tone::Success, "Java is ready", "Nodexity picks the right one for each server.");
            } else if result["results"].as_array().is_some_and(|all| all.iter().any(|r| r["error"] == "Download stopped")) {
                app.notify(Tone::Info, "Java download", "Stopped. You can start it again any time.");
            } else {
                let error = result["error"].as_str().unwrap_or("Some downloads failed. The list shows which.");
                app.notify(Tone::Error, "Java download", error);
            }
            busy.try_set(false);
            // The dashboard's Java badge was filled in at app start.
            app.check_java();
            load();
            if let Some(done) = on_done {
                done.try_run(());
            }
        });
    };

    let row = move |r: Value| {
        let major = number(&r, "major");
        let installed = r["installed"] == true;
        let error = r["error"].as_str().map(String::from);
        let detail = if let Some(version) = r["found"].as_str() {
            format!("Found on this computer ({version})")
        } else if installed {
            "Already downloaded".to_string()
        } else if let Some(error) = &error {
            error.clone()
        } else {
            format!("{} MB, {}", megabytes(number(&r, "size")), r["publisher"].as_str().unwrap_or(""))
        };
        let unavailable = installed || error.is_some();
        view! {
            <label class="java-row">
                <input type="checkbox"
                    prop:checked=move || installed || (!unavailable && !skipped.with(|s| s.contains(&major)))
                    disabled=move || unavailable || running()
                    on:change=move |e| {
                        let on = event_target_checked(&e);
                        skipped.update(|s| if on { s.remove(&major); } else { s.insert(major); });
                    } />
                <span><strong>"Java "{major}</strong>" · "{used_by(major)}</span>
                <span class="java-detail">{move || states.with(|s| s.get(&major).cloned()).unwrap_or_else(|| detail.clone())}</span>
            </label>
        }
    };

    view! {
        <div class="java-downloads">
            {move || match rows.get() {
                None => view! { <p class="setting-hint">"Checking which Java versions can be downloaded..."</p> }.into_any(),
                Some(found) if found.is_empty() => view! { <p class="setting-hint">"Could not get the list."</p> }.into_any(),
                Some(found) => found.into_iter().map(row).collect_view().into_any(),
            }}
            <div class="java-actions">
                <button class="btn-primary text-xs px-4 py-2 disabled:opacity-50" on:click=download
                    disabled=move || running() || chosen.with(Vec::is_empty)>
                    {move || {
                        let size: u64 = chosen.with(|c| c.iter().map(|c| c.1).sum());
                        if running() { "Downloading...".to_string() }
                        else if size == 0 { "Nothing to download".to_string() }
                        else { format!("Download Java ({} MB)", megabytes(size)) }
                    }}
                </button>
                <button class="btn-secondary text-xs px-3 py-2" disabled=move || busy.get()
                    on:click=move |_| { states.update(HashMap::clear); rows.set(None); load(); }>"Check again"</button>
                {move || running().then(|| view! {
                    <button class="btn-secondary text-xs px-3 py-2"
                        on:click=|_| spawn_local(async { let _ = api::reply("stop_java_download", json!({})).await; })>"Stop download"</button>
                })}
                // Another way to get Java if these downloads fail.
                <button class="btn-secondary text-xs px-3 py-2"
                    on:click=|_| crate::window::open_external("https://adoptium.net/")>"Get Java yourself ↗"</button>
            </div>
            <p class="setting-hint">
                "Free OpenJDK builds, downloaded from their publishers (Eclipse Temurin, or Azul Zulu where Temurin has none) under the GPL with the Classpath Exception. They are kept in Nodexity's own folder and do not change the Java on your computer."
            </p>
        </div>
    }
}
