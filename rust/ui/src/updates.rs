//! "What's new", the offer of a newer release, and the About tab's update section.
use crate::api;
use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Clone, Deserialize)]
pub struct PatchNote {
    pub version: String,
    pub items: Vec<String>,
}

#[derive(Clone)]
struct Found {
    version: String,
    can_install: bool,
}

fn found(reply: &Value) -> Option<Found> {
    let version = reply["version"].as_str().filter(|v| !v.is_empty())?.to_string();
    Some(Found { version, can_install: reply["canInstall"] == true })
}

fn notes_of(info: &Value, key: &str) -> Vec<PatchNote> {
    Vec::<PatchNote>::deserialize(&info[key]).unwrap_or_default()
}

#[component]
pub fn NotesDialog(title: &'static str, notes: Vec<PatchNote>, on_close: Callback<()>) -> impl IntoView {
    view! {
        <div class="nodexity-app app-confirm-dialog fixed inset-0 z-[9998] flex items-center justify-center bg-background/80 backdrop-blur-sm p-6">
            <div class="system-card w-full max-w-lg p-6 max-h-[80vh] flex flex-col" role="dialog" aria-label=title>
                <div class="text-lg font-semibold text-text-primary font-mono mb-3">{title}</div>
                <div class="overflow-y-auto pr-2">
                    {notes.into_iter().map(|note| view! {
                        <div class="mb-4">
                            <div class="text-sm font-semibold text-text-primary font-mono mb-1">"Version "{note.version}</div>
                            <ul class="list-disc pl-5 text-sm text-text-secondary font-mono space-y-1">
                                {note.items.into_iter().map(|item| view! { <li>{item}</li> }).collect_view()}
                            </ul>
                        </div>
                    }).collect_view()}
                </div>
                <div class="flex justify-end mt-3">
                    <button class="btn-primary" on:click=move |_| on_close.run(())>"Close"</button>
                </div>
            </div>
        </div>
    }
}

#[component]
fn UpdateDialog(version: String, can_install: bool, on_close: Callback<()>) -> impl IntoView {
    let busy = RwSignal::new(false);
    let error = RwSignal::new(String::new());
    let update = move |_| {
        spawn_local(async move {
            if !can_install {
                let _ = api::call::<Value>("open_download_page", json!({})).await;
                on_close.try_run(());
                return;
            }
            busy.set(true);
            error.set(String::new());
            let result = api::reply("install_update", json!({})).await;
            // On success the app restarts, so only a failure comes back to the screen.
            if result["success"] != true {
                let message = result["error"].as_str().filter(|e| !e.is_empty()).unwrap_or("The update failed");
                error.try_set(message.to_string());
                busy.try_set(false);
            }
        });
    };
    view! {
        <div class="nodexity-app app-confirm-dialog fixed inset-0 z-[9998] flex items-center justify-center bg-background/80 backdrop-blur-sm p-6">
            <div class="system-card w-full max-w-md p-6" role="dialog" aria-label="Update available">
                <div class="text-lg font-semibold text-text-primary font-mono mb-3">"Update available"</div>
                <div class="text-sm text-text-secondary font-mono mb-2">"Nodexity "{version}" is ready."</div>
                <div class="text-xs text-text-muted font-mono mb-4">
                    {if can_install { "Nodexity will restart. Running servers will stop." } else { "Download it from the releases page." }}
                </div>
                {move || (!error.get().is_empty()).then(|| view! { <div class="text-xs text-red-400 font-mono mb-4">{error.get()}</div> })}
                <div class="flex justify-end gap-3">
                    <button class="btn-secondary" on:click=move |_| on_close.run(()) disabled=move || busy.get()>"Later"</button>
                    {move || (!error.get().is_empty()).then(|| view! {
                        <button class="btn-secondary" on:click=move |_| api::send("open_download_page", json!({}))>"Download page"</button>
                    })}
                    <button class="btn-primary" on:click=update disabled=move || busy.get()>
                        {move || if busy.get() { "Updating…" } else if can_install { "Update now" } else { "Open page" }}
                    </button>
                </div>
            </div>
        </div>
    }
}

/// Shows "What's new" once after an update, and offers a newer release.
#[component]
pub fn UpdateCenter() -> impl IntoView {
    let unseen = RwSignal::new(Vec::<PatchNote>::new());
    let update = RwSignal::new(None::<Found>);
    let check = move || {
        spawn_local(async move {
            let Ok(settings) = api::call::<Value>("get_app_settings", json!({})).await else { return };
            if settings["autoUpdateCheck"] == false {
                return;
            }
            let reply = api::reply("check_for_update", json!({})).await;
            if reply["success"] == true {
                if let Some(newer) = found(&reply) {
                    update.try_set(Some(newer));
                }
            }
        });
    };
    spawn_local(async move {
        if let Ok(info) = api::call::<Value>("get_app_info", json!({})).await {
            let notes = notes_of(&info, "unseen");
            if !notes.is_empty() {
                unseen.try_set(notes);
            }
        }
    });
    let first = set_timeout_with_handle(check, Duration::from_secs(5)).ok();
    let daily = set_interval_with_handle(check, Duration::from_secs(24 * 60 * 60)).ok();
    on_cleanup(move || {
        if let Some(timer) = first {
            timer.clear();
        }
        if let Some(timer) = daily {
            timer.clear();
        }
    });
    let showing_notes = Memo::new(move |_| unseen.with(|n| !n.is_empty()));
    view! {
        {move || if showing_notes.get() {
            Some(view! {
                <NotesDialog title="What's new" notes=unseen.get_untracked() on_close=Callback::new(move |()| unseen.set(Vec::new())) />
            }.into_any())
        } else {
            update.get().map(|newer| view! {
                <UpdateDialog version=newer.version can_install=newer.can_install on_close=Callback::new(move |()| update.set(None)) />
            }.into_any())
        }}
    }
}

/// Version, patch notes and update check for the About tab.
#[component]
pub fn AboutUpdates() -> impl IntoView {
    let notes = RwSignal::new(Vec::<PatchNote>::new());
    let open = RwSignal::new(false);
    let status = RwSignal::new("");
    let update = RwSignal::new(None::<Found>);
    spawn_local(async move {
        if let Ok(info) = api::call::<Value>("get_app_info", json!({})).await {
            notes.try_set(notes_of(&info, "notes"));
        }
    });
    let check = move |_| {
        status.set("Checking…");
        spawn_local(async move {
            let reply = api::reply("check_for_update", json!({})).await;
            if reply["success"] != true {
                status.try_set("Could not check for updates.");
            } else if let Some(newer) = found(&reply) {
                status.try_set("");
                update.try_set(Some(newer));
            } else {
                status.try_set("You have the newest version.");
            }
        });
    };
    view! {
        <div class="mb-6">
            <div class="flex items-center gap-3">
                <button class="btn-secondary" on:click=move |_| open.set(true)>"Patch notes"</button>
                <button class="btn-secondary" on:click=check>"Check for updates"</button>
                <span class="text-xs text-text-muted font-mono">{move || status.get()}</span>
            </div>
            {move || open.get().then(|| view! {
                <NotesDialog title="Patch notes" notes=notes.get() on_close=Callback::new(move |()| open.set(false)) />
            })}
            {move || update.get().map(|newer| view! {
                <UpdateDialog version=newer.version can_install=newer.can_install on_close=Callback::new(move |()| update.set(None)) />
            })}
        </div>
    }
}
