use super::{files::{format_size, FileEditor}, plugins::format_date};
use crate::{api, state::{use_app, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};

fn world_size(bytes: f64) -> String {
    if bytes < 1024.0 * 1024.0 * 1024.0 {
        format_size(bytes)
    } else {
        format!("{:.2} GB", bytes / (1024.0 * 1024.0 * 1024.0))
    }
}

#[component]
pub fn WorldManager(server_name: String) -> impl IntoView {
    let app = use_app();
    let server = StoredValue::new(server_name);
    let worlds = RwSignal::new(Vec::<Value>::new());
    let loading = RwSignal::new(true);
    let deleting = RwSignal::new(None::<String>);
    let confirm = RwSignal::new(None::<String>);
    let files_path = RwSignal::new(None::<String>);

    let args = json!({ "serverName": server.get_value() });
    spawn_local(async move {
        let result = api::reply("list_worlds", args).await;
        if result["success"] == true {
            worlds.try_set(result["worlds"].as_array().cloned().unwrap_or_default());
        }
        loading.try_set(false);
    });

    // The first press asks, the second deletes.
    let delete = move |name: String| {
        if confirm.with_untracked(|c| c.as_deref() != Some(name.as_str())) {
            confirm.set(Some(name));
            return;
        }
        deleting.set(Some(name.clone()));
        let args = json!({ "serverName": server.get_value(), "worldName": name });
        spawn_local(async move {
            let result = api::reply("delete_world", args).await;
            if result["success"] == true {
                worlds.try_update(|all| all.retain(|w| w["name"] != name.as_str()));
                app.notify(Tone::Success, "World deleted", format!("\"{name}\" has been permanently deleted."));
            } else {
                let error = result["error"].as_str().filter(|e| !e.is_empty()).unwrap_or("Could not delete the world.");
                app.notify(Tone::Error, "Delete failed", error);
            }
            confirm.try_set(None);
            deleting.try_set(None);
        });
    };

    let list = move || {
        if loading.get() {
            view! {
                <div class="text-center py-8">
                    <div class="text-text-muted font-mono text-sm">"Loading worlds..."</div>
                </div>
            }.into_any()
        } else if worlds.with(Vec::is_empty) {
            view! {
                <div class="system-card p-12 text-center">
                    <div class="text-4xl mb-4 opacity-20">"🌍"</div>
                    <h3 class="text-lg font-semibold text-text-primary font-mono mb-2">"NO WORLDS FOUND"</h3>
                    <p class="text-text-muted font-mono text-sm">"Worlds will appear here once your server generates them"</p>
                </div>
            }.into_any()
        } else {
            view! {
                <div class="space-y-3">
                    {worlds.get().into_iter().map(|world| {
                        let name = world["name"].as_str().unwrap_or("").to_string();
                        let size = world_size(world["size"].as_f64().unwrap_or(0.0));
                        let date = format_date(world["modified"].as_str().unwrap_or(""));
                        let own = StoredValue::new(name.clone());
                        let busy = move || deleting.with(|d| d.as_deref() == Some(own.get_value().as_str()));
                        let asking = move || confirm.with(|c| c.as_deref() == Some(own.get_value().as_str()));
                        view! {
                            <div class="system-card p-6 fade-in">
                                <div class="flex items-center gap-4 flex-wrap">
                                    <span class="text-4xl">"🌍"</span>
                                    <div class="flex-1 min-w-0">
                                        <h3 class="text-lg font-semibold text-text-primary font-mono mb-2">{name}</h3>
                                        <div class="flex items-center gap-4 text-sm text-text-secondary font-mono">
                                            <span>"Size: "{size}</span>
                                            <span>"Modified: "{date}</span>
                                        </div>
                                    </div>
                                    <div class="flex items-center gap-2">
                                        <button on:click=move |_| files_path.set(Some(own.get_value())) class="btn-secondary text-xs px-3 py-1.5 press">"EDIT FILES"</button>
                                        <button on:click=move |_| delete(own.get_value()) disabled=busy
                                            class=move || format!("text-xs px-3 py-1.5 font-mono uppercase tracking-wider transition-colors disabled:opacity-50 {}{}",
                                                if asking() { "bg-red-500 hover:bg-red-600 text-white" } else { "bg-red-500/20 hover:bg-red-500/30 border border-red-500/50 text-red-400" },
                                                if busy() { "" } else { " press" })>
                                            {move || if busy() { "DELETING..." } else if asking() { "CONFIRM DELETE" } else { "DELETE" }}
                                        </button>
                                    </div>
                                </div>
                            </div>
                        }
                    }).collect_view()}
                </div>
            }.into_any()
        }
    };

    view! {
        <div class="h-full overflow-y-auto p-8 custom-scrollbar">
            <div class="max-w-4xl mx-auto">
                <div class="mb-6">
                    <h2 class="text-xl font-semibold text-text-primary font-mono mb-2">"World Manager"</h2>
                    <p class="text-text-secondary font-mono text-sm">"View and manage your server worlds"</p>
                </div>
                {list}
            </div>

            {move || files_path.get().map(|path| view! {
                <div class="fixed inset-0 z-50 flex items-center justify-center bg-background/80 backdrop-blur-sm p-6">
                    <div class="system-card w-full max-w-5xl overflow-hidden relative flex flex-col bg-background border border-border rounded-lg shadow-xl"
                        style="height: 85vh; max-height: 85vh">
                        <div class="flex items-center justify-between border-b border-border bg-background-secondary px-4 py-3 flex-shrink-0">
                            <div class="text-sm font-mono text-text-secondary">"World Files: "{path.clone()}</div>
                            <button on:click=move |_| files_path.set(None) class="btn-secondary text-xs px-3 py-1 press">"CLOSE"</button>
                        </div>
                        <div class="flex-1 min-h-0 overflow-hidden flex flex-col">
                            <FileEditor server_name=server.get_value() initial_path=path />
                        </div>
                    </div>
                </div>
            })}
        </div>
    }
}
