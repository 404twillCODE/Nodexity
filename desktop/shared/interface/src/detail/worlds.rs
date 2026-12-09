use super::{files::{format_size, FileEditor}, plugins::format_date};
use crate::{api, state::{use_app, App, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};

fn world_size(bytes: f64) -> String {
    if bytes < 1024.0 * 1024.0 * 1024.0 {
        format_size(bytes)
    } else {
        format!("{:.2} GB", bytes / (1024.0 * 1024.0 * 1024.0))
    }
}

fn str_of(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or("").to_string()
}

async fn sleep(ms: i32) {
    let done = js_sys::Promise::new(&mut |resolve, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(done).await;
}

#[derive(Clone, Copy)]
struct Worlds {
    app: App,
    server: StoredValue<String>,
    worlds: RwSignal<Vec<Value>>,
    backups: RwSignal<Vec<Value>>,
    loading: RwSignal<bool>,
    /// What is being done right now. Only one change at a time.
    busy: RwSignal<Option<String>>,
    /// The button waiting for its second press.
    confirm: RwSignal<Option<String>>,
    /// When it was armed, so a double click does not count as the second press.
    armed: StoredValue<f64>,
    /// Folders an interrupted restore left behind.
    unfinished: RwSignal<Vec<String>>,
    /// The world being renamed and the name typed so far.
    renaming: RwSignal<Option<(String, String)>>,
    /// Kept after a refused create, so nothing has to be typed again.
    new_name: RwSignal<String>,
    seed: RwSignal<String>,
}

impl Worlds {
    fn args(&self, more: Value) -> Value {
        let mut args = json!({ "serverName": self.server.get_value() });
        if let (Some(all), Some(more)) = (args.as_object_mut(), more.as_object()) {
            all.extend(more.clone());
        }
        args
    }

    async fn load(self) {
        // This screen may have been opened while an earlier change is still running: wait for it.
        let mut waited = false;
        let worlds = loop {
            let worlds = api::reply("list_worlds", self.args(json!({}))).await;
            if worlds["changing"] != true {
                break worlds;
            }
            waited = true;
            if self.busy.try_set(Some("A change is still running...".to_string())).is_some() {
                return;
            }
            sleep(1000).await;
        };
        if waited {
            self.busy.try_set(None);
        }
        if worlds["success"] == true {
            self.worlds.try_set(worlds["worlds"].as_array().cloned().unwrap_or_default());
            self.unfinished.try_set(worlds["unfinished"].as_array().into_iter().flatten().filter_map(|n| n.as_str().map(String::from)).collect());
        }
        let backups = api::reply("list_world_backups", self.args(json!({}))).await;
        if backups["success"] == true {
            self.backups.try_set(backups["backups"].as_array().cloned().unwrap_or_default());
        }
        self.loading.try_set(false);
    }

    /// Runs one change, says how it went and reads the list again.
    fn run(self, command: &'static str, more: Value, doing: &str, done: String) {
        if self.busy.with_untracked(Option::is_some) {
            return;
        }
        self.confirm.set(None);
        self.busy.set(Some(doing.to_string()));
        let args = self.args(more);
        spawn_local(async move {
            let result = api::reply(command, args).await;
            if result["success"] == true {
                self.app.notify(Tone::Success, "Done", done);
                self.renaming.try_set(None);
                if command == "create_world" {
                    self.new_name.try_set(String::new());
                    self.seed.try_set(String::new());
                }
            } else {
                let error = result["error"].as_str().filter(|e| !e.is_empty()).unwrap_or("Something went wrong.");
                self.app.notify(Tone::Error, "That did not work", error);
            }
            self.load().await;
            self.busy.try_set(None);
        });
    }

    /// A button that only acts on its second press.
    fn twice(self, key: String, label: &'static str, ask: &'static str, disabled: Signal<bool>, act: impl Fn() + 'static) -> impl IntoView {
        let own = StoredValue::new(key);
        let asking = move || self.confirm.with(|c| c.as_deref() == Some(own.get_value().as_str()));
        view! {
            <button disabled=disabled
                on:click=move |_| {
                    if !asking() {
                    self.armed.set_value(js_sys::Date::now());
                    self.confirm.set(Some(own.get_value()));
                } else if js_sys::Date::now() - self.armed.get_value() > 600.0 {
                    act()
                }
                }
                class=move || format!("text-xs px-3 py-1.5 font-mono uppercase tracking-wider transition-colors disabled:opacity-50 press {}",
                    if asking() { "bg-red-500 hover:bg-red-600 text-white" } else { "bg-red-500/20 hover:bg-red-500/30 border border-red-500/50 text-red-400" })>
                {move || if asking() { ask } else { label }}
            </button>
        }
    }
}

#[component]
pub fn WorldManager(server_name: String) -> impl IntoView {
    let app = use_app();
    let w = Worlds {
        app,
        server: StoredValue::new(server_name),
        worlds: RwSignal::new(Vec::new()),
        backups: RwSignal::new(Vec::new()),
        loading: RwSignal::new(true),
        busy: RwSignal::new(None),
        confirm: RwSignal::new(None),
        armed: StoredValue::new(0.0),
        unfinished: RwSignal::new(Vec::new()),
        renaming: RwSignal::new(None),
        new_name: RwSignal::new(String::new()),
        seed: RwSignal::new(String::new()),
    };
    let files_path = RwSignal::new(None::<String>);
    let (new_name, seed) = (w.new_name, w.seed);
    // Worlds can only be changed while the server is stopped.
    let running = Memo::new(move |_| {
        let name = w.server.get_value();
        app.servers.with(|all| all.iter().any(|s| s.id == name && s.status != "STOPPED"))
    });
    // Read again when the server starts or stops: a run creates and changes world folders.
    Effect::new(move |_| {
        running.track();
        spawn_local(w.load());
    });
    let locked = Signal::derive(move || running.get() || w.busy.with(Option::is_some));
    let input = "bg-background border border-border px-3 py-2 text-text-primary font-mono text-sm focus:outline-none focus:border-accent/50 rounded";
    let button = "btn-secondary text-xs px-3 py-1.5 press disabled:opacity-50";

    let create = move |_| {
        let name = new_name.get_untracked().trim().to_string();
        if name.is_empty() {
            return;
        }
        w.run("create_world", json!({ "worldName": name, "seed": seed.get_untracked() }), "Creating...",
            format!("Start the server to generate \"{name}\"."));
    };

    let card = move |world: Value| {
        let name = str_of(&world, "name");
        let own = StoredValue::new(name.clone());
        let active = world["active"] == true;
        let generated = world["generated"] == true;
        let details = if generated {
            format!("Size: {}   Modified: {}", world_size(world["size"].as_f64().unwrap_or(0.0)), format_date(&str_of(&world, "modified")))
        } else {
            "Not generated yet. The server creates it when it runs; the details appear after it stops.".to_string()
        };
        let editing = move || w.renaming.with(|r| r.as_ref().is_some_and(|r| r.0 == own.get_value()));
        let rename = move || {
            let Some((from, to)) = w.renaming.get_untracked() else { return };
            let to = to.trim().to_string();
            w.run("rename_world", json!({ "worldName": from, "newName": to }), "Renaming...", format!("Renamed to \"{to}\"."));
        };
        view! {
            <div class="system-card p-6 fade-in">
                <div class="flex items-center gap-4 flex-wrap">
                    <span class="text-4xl">"🌍"</span>
                    <div class="flex-1 min-w-0">
                        <h3 class="text-lg font-semibold text-text-primary font-mono mb-2">
                            {name}
                            {active.then(|| view! { <span class="ml-3 text-xs text-accent uppercase tracking-wider">"In use"</span> })}
                        </h3>
                        <div class="text-sm text-text-secondary font-mono whitespace-pre-wrap">{details}</div>
                    </div>
                    {generated.then(|| view! {
                        <div class="flex items-center gap-2 flex-wrap">
                            {(!active).then(|| view! {
                                <button disabled=locked class=button on:click=move |_| w.run("switch_world", json!({ "worldName": own.get_value() }), "Switching...",
                                    format!("The server will use \"{}\" from its next start.", own.get_value()))>"Use"</button>
                            })}
                            <button disabled=locked class=button on:click=move |_| w.renaming.set(Some((own.get_value(), own.get_value())))>"Rename"</button>
                            <button disabled=locked class=button on:click=move |_| w.run("back_up_world", json!({ "worldName": own.get_value() }), "Backing up...",
                                format!("Backed up \"{}\".", own.get_value()))>"Back up"</button>
                            <button class=button disabled=move || w.busy.with(Option::is_some) on:click=move |_| files_path.set(Some(own.get_value()))>"Edit files"</button>
                            {w.twice(format!("delete {}", own.get_value()), "Delete", "Confirm delete", locked, move || {
                                w.run("delete_world", json!({ "worldName": own.get_value() }), "Deleting...",
                                    format!("\"{}\" has been permanently deleted.", own.get_value()))
                            })}
                        </div>
                    })}
                </div>
                {move || editing().then(|| view! {
                    <div class="mt-4 flex items-center gap-2 flex-wrap">
                        <input type="text" maxlength="48" class=input
                            prop:value=move || w.renaming.with(|r| r.as_ref().map(|r| r.1.clone()).unwrap_or_default())
                            on:input=move |e| w.renaming.update(|r| if let Some(r) = r { r.1 = event_target_value(&e) })
                            on:keydown=move |e| if e.key() == "Enter" { rename() } />
                        <button disabled=locked class=button on:click=move |_| rename()>"Save name"</button>
                        <button class=button on:click=move |_| w.renaming.set(None)>"Cancel"</button>
                    </div>
                })}
            </div>
        }
    };

    let backup_row = move |backup: Value| {
        let world = StoredValue::new(str_of(&backup, "world"));
        let id = StoredValue::new(str_of(&backup, "id"));
        let args = move || json!({ "worldName": world.get_value(), "backupId": id.get_value() });
        let created = js_sys::Date::new(&str_of(&backup, "created").into()).to_locale_string("default", &wasm_bindgen::JsValue::UNDEFINED);
        view! {
            <div class="flex items-center gap-4 flex-wrap border-t border-border pt-3">
                <div class="flex-1 min-w-0 font-mono text-sm">
                    <div class="text-text-primary">{world.get_value()}</div>
                    <div class="text-text-muted text-xs">{String::from(created)}" · "{world_size(backup["size"].as_f64().unwrap_or(0.0))}</div>
                </div>
                {w.twice(format!("restore {} {}", world.get_value(), id.get_value()), "Restore", "Replace the current world?", locked, move || {
                    w.run("restore_world_backup", args(), "Restoring...", format!("Restored \"{}\".", world.get_value()))
                })}
                {w.twice(format!("remove {} {}", world.get_value(), id.get_value()), "Delete", "Confirm delete",
                    Signal::derive(move || w.busy.with(Option::is_some)), move || {
                    w.run("delete_world_backup", args(), "Deleting backup...", "Backup deleted.".to_string())
                })}
            </div>
        }
    };

    let list = move || {
        if w.loading.get() {
            view! {
                <div class="text-center py-8">
                    <div class="text-text-muted font-mono text-sm">"Loading worlds..."</div>
                </div>
            }.into_any()
        } else {
            view! {
                <div class="space-y-3">{w.worlds.get().into_iter().map(card).collect_view()}</div>
            }.into_any()
        }
    };

    view! {
        <div class="h-full overflow-y-auto p-8 custom-scrollbar">
            <div class="max-w-4xl mx-auto space-y-6">
                <div>
                    <h2 class="text-xl font-semibold text-text-primary font-mono mb-2">"World Manager"</h2>
                    <p class="text-text-secondary font-mono text-sm">
                        {move || if running.get() { "Stop the server to change its worlds." } else { "Create, switch, rename, back up and restore this server's worlds." }}
                    </p>
                    {move || w.busy.get().map(|doing| view! { <p class="text-accent font-mono text-sm mt-2">{doing}</p> })}
                </div>
                <div class="system-card p-6">
                    <h3 class="text-sm font-semibold text-text-primary font-mono mb-4 uppercase tracking-wider">"New world"</h3>
                    <div class="flex items-center gap-2 flex-wrap">
                        <input type="text" maxlength="48" placeholder="Name" class=input
                            prop:value=move || new_name.get() on:input=move |e| new_name.set(event_target_value(&e)) />
                        <input type="text" placeholder="Seed (optional)" class=input
                            prop:value=move || seed.get() on:input=move |e| seed.set(event_target_value(&e)) />
                        <button on:click=create disabled=locked class="btn-primary text-xs px-4 py-2 press disabled:opacity-50">"Create"</button>
                    </div>
                    <p class="text-xs text-text-muted font-mono mt-2">"The server switches to the new world and generates it on its next start."</p>
                </div>
                {move || w.unfinished.with(|u| (!u.is_empty() && w.busy.with(Option::is_none)).then(|| u.join(", "))).map(|folders| view! {
                    <div class="system-card p-4 border-2 border-red-500/50 text-sm font-mono text-red-400">
                        "A restore did not finish. These folders are still in the server folder and may hold your only copy of a world: "{folders}". Check them in the Files tab before starting the server."
                    </div>
                })}
                {list}
                <div class="system-card p-6 space-y-3">
                    <h3 class="text-sm font-semibold text-text-primary font-mono uppercase tracking-wider">"Backups"</h3>
                    {move || if w.backups.with(Vec::is_empty) {
                        view! { <p class="text-text-muted font-mono text-sm">"No world backups yet. Press Back up on a world."</p> }.into_any()
                    } else {
                        w.backups.get().into_iter().map(backup_row).collect_view().into_any()
                    }}
                </div>
            </div>

            {move || files_path.get().map(|path| view! {
                <div class="fixed inset-0 z-50 flex items-center justify-center bg-background/80 backdrop-blur-sm p-6">
                    <div class="system-card w-full max-w-5xl overflow-hidden relative flex flex-col bg-background border border-border rounded-lg shadow-xl"
                        style="height: 85vh; max-height: 85vh">
                        <div class="flex items-center justify-between border-b border-border bg-background-secondary px-4 py-3 flex-shrink-0">
                            <div class="text-sm font-mono text-text-secondary">"World Files: "{path.clone()}</div>
                            <button on:click=move |_| files_path.set(None) class="btn-secondary text-xs px-3 py-1 press">"Close"</button>
                        </div>
                        <div class="flex-1 min-h-0 overflow-hidden flex flex-col">
                            <FileEditor server_name=w.server.get_value() initial_path=path />
                        </div>
                    </div>
                </div>
            })}
        </div>
    }
}
