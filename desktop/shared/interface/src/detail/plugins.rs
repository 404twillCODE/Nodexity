//! Installed add-ons and the Modrinth installer. Plugins and mods share this screen.
use super::files::{format_size, FileEditor};
use crate::{api, state::{use_app, App, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};
use wasm_bindgen::{JsCast, JsValue};

pub(super) fn format_date(date: &str) -> String {
    js_sys::Date::new(&JsValue::from_str(date)).to_locale_date_string("default", &JsValue::UNDEFINED).into()
}

/// Lower case letters and digits only, without `.jar`.
fn normalize(name: &str) -> String {
    let lower = name.to_lowercase();
    let lower = lower.strip_suffix(".disabled").unwrap_or(&lower);
    lower.strip_suffix(".jar").unwrap_or(&lower).chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}

fn field(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or("").to_string()
}

fn known_version(value: &Value) -> Option<String> {
    value["version"].as_str().filter(|v| !matches!(*v, "" | "manual" | "unknown")).map(String::from)
}

#[derive(Clone, Copy)]
struct Addons {
    mods: bool,
    server: StoredValue<String>,
    installed: RwSignal<Vec<Value>>,
    found: RwSignal<Vec<Value>>,
    loading: RwSignal<bool>,
    loading_found: RwSignal<bool>,
    deleting: RwSignal<Option<String>>,
    installing: RwSignal<Option<String>>,
    supports: RwSignal<Option<bool>>,
    version: RwSignal<Option<String>>,
    loader: RwSignal<String>,
    /// An opening number and the folder, so each opening is a fresh file editor.
    config: RwSignal<Option<(u32, String)>>,
    openings: StoredValue<u32>,
    /// What Modrinth said about each installed file, by name.
    updates: RwSignal<Value>,
    checking: RwSignal<bool>,
    /// The file being switched on or off, or updated.
    changing: RwSignal<Option<String>>,
}

impl Addons {
    fn pick(&self, plugin: &'static str, a_mod: &'static str) -> &'static str {
        if self.mods { a_mod } else { plugin }
    }

    fn args(&self) -> Value {
        json!({ "serverName": self.server.get_value() })
    }

    async fn check_support(self) {
        let command = self.pick("check_jar_supports_plugins", "check_jar_supports_mods");
        let key = self.pick("supportsPlugins", "supportsMods");
        let args = self.args();
        let name = self.server.get_value();
        let supports = api::reply(command, args.clone()).await[key] == true;
        // `Some` back means the screen has gone.
        if self.supports.try_set(Some(supports)).is_some() || !supports {
            return;
        }
        let Ok(servers) = api::call::<Vec<Value>>("list_servers", json!({})).await else { return };
        let server = servers.into_iter().find(|s| s["name"] == name.as_str()).unwrap_or(Value::Null);
        let version = match known_version(&server) {
            Some(version) => Some(version),
            None => api::call::<Value>("get_server_config", args).await.ok().and_then(|c| known_version(&c)),
        };
        if let Some(version) = version {
            self.version.try_set(Some(version));
        }
        let forge = field(&server, "serverType").to_lowercase() == "forge";
        self.loader.try_set(if forge { "forge" } else { "fabric" }.to_string());
    }

    async fn load(self) {
        let command = self.pick("list_plugins", "list_mods");
        let (list, key) = (self.pick("plugins", "mods"), self.pick("supportsPlugins", "supportsMods"));
        let Some(name) = self.server.try_get_value() else { return };
        self.loading.try_set(true);
        let result = api::reply(command, json!({ "serverName": name })).await;
        if result["success"] == true {
            self.installed.try_set(result[list].as_array().cloned().unwrap_or_default());
            if let Some(supports) = result[key].as_bool() {
                if self.supports.try_get_untracked().is_some_and(|s| s != Some(supports)) {
                    self.supports.set(Some(supports));
                }
            }
        }
        self.loading.try_set(false);
    }

    fn check_updates(self, app: App) {
        self.checking.set(true);
        let command = self.pick("check_plugin_updates", "check_mod_updates");
        let args = self.args();
        spawn_local(async move {
            let result = api::reply(command, args).await;
            if result["success"] == true {
                self.updates.try_set(result["addons"].clone());
            } else {
                let error = result["error"].as_str().filter(|e| !e.is_empty()).unwrap_or("Could not check for updates.");
                app.notify(Tone::Error, "Update check failed", error);
            }
            self.checking.try_set(false);
        });
    }

    /// Switches a file on or off (`Some`), or replaces it with the newer version (`None`).
    fn change(self, app: App, name: String, enabled: Option<bool>) {
        self.changing.set(Some(name.clone()));
        let command = match enabled {
            Some(_) => self.pick("set_plugin_enabled", "set_mod_enabled"),
            None => self.pick("update_plugin", "update_mod"),
        };
        let mut args = self.args();
        args[self.pick("pluginName", "modName")] = json!(name);
        if let Some(enabled) = enabled {
            args["enabled"] = json!(enabled);
        }
        spawn_local(async move {
            let result = api::reply(command, args).await;
            if result["success"] == true {
                // The file may have a new name, so carry what is known over to it.
                let new_name = field(&result, "name");
                self.updates.try_update(|all| {
                    if let Some(all) = all.as_object_mut() {
                        let known = all.remove(&name);
                        let state = if enabled.is_some() { known } else { Some(json!({ "state": "current" })) };
                        if let Some(state) = state {
                            all.insert(new_name.clone(), state);
                        }
                    }
                });
                let done = match enabled {
                    Some(true) => "Turned on. It loads on the next start.",
                    Some(false) => "Turned off. The server will skip it from the next start.",
                    None => "Updated. It loads on the next start.",
                };
                app.notify(Tone::Success, new_name, done);
                self.load().await;
            } else {
                let error = result["error"].as_str().filter(|e| !e.is_empty()).unwrap_or("Something went wrong.");
                app.notify(Tone::Error, "That did not work", error);
            }
            self.changing.try_set(None);
        });
    }

    fn delete(self, app: App, name: String) {
        self.deleting.set(Some(name.clone()));
        let command = self.pick("delete_plugin", "delete_mod");
        let mut args = self.args();
        args[self.pick("pluginName", "modName")] = json!(name);
        let fallback = self.pick("Unable to delete the plugin.", "Unable to delete the mod.");
        spawn_local(async move {
            let result = api::reply(command, args).await;
            if result["success"] == true {
                self.load().await;
            } else {
                let error = result["error"].as_str().filter(|e| !e.is_empty()).unwrap_or(fallback);
                app.notify(Tone::Error, "Delete failed", error);
            }
            self.deleting.try_set(None);
        });
    }

    fn install(self, app: App, project: String, title: String) {
        let Some(version) = self.version.get_untracked() else {
            app.notify(Tone::Error, "Install failed", "Minecraft version not available.");
            return;
        };
        self.installing.set(Some(project.clone()));
        let command = self.pick("install_modrinth_plugin", "install_modrinth_mod");
        let done = self.pick("Plugin installed", "Mod installed");
        let fallback = self.pick("Unable to install the plugin.", "Unable to install the mod.");
        let mut args = self.args();
        args["projectId"] = json!(project);
        args["minecraftVersion"] = json!(version);
        spawn_local(async move {
            let result = api::reply(command, args).await;
            if result["success"] == true {
                app.notify(Tone::Success, done, format!("{title} is ready."));
                self.load().await;
            } else {
                let error = result["error"].as_str().filter(|e| !e.is_empty()).unwrap_or(fallback);
                app.notify(Tone::Error, "Install failed", error);
            }
            self.installing.try_set(None);
        });
    }

    fn open_config(self, name: String) {
        let server = self.server.get_value();
        spawn_local(async move {
            let list = |path: String| api::reply("get_server_files", json!({ "serverName": server.clone(), "filePath": path }));
            let path = if self.mods {
                if list("config".into()).await["success"] == true { "config".to_string() } else { ".".to_string() }
            } else {
                let name = name.strip_suffix(".disabled").map(String::from).unwrap_or(name);
                let base = if name.to_ascii_lowercase().ends_with(".jar") { name[..name.len() - 4].to_string() } else { name };
                let preferred = format!("plugins/{base}");
                if list(preferred.clone()).await["success"] == true {
                    preferred
                } else {
                    let root = list("plugins".into()).await;
                    let wanted = normalize(&base);
                    root["items"]
                        .as_array()
                        .filter(|_| root["success"] == true)
                        .and_then(|items| items.iter().find(|i| i["type"] == "directory" && normalize(&field(i, "name")).starts_with(&wanted)))
                        .map_or_else(|| "plugins".to_string(), |dir| format!("plugins/{}", field(dir, "name")))
                }
            };
            let Some(opening) = self.openings.try_get_value() else { return };
            self.openings.set_value(opening + 1);
            self.config.try_set(Some((opening + 1, path)));
        });
    }
}

#[component]
pub(super) fn AddonManager(server_name: String, mods: bool) -> impl IntoView {
    let app = use_app();
    let a = Addons {
        mods,
        server: StoredValue::new(server_name),
        installed: RwSignal::new(Vec::new()),
        found: RwSignal::new(Vec::new()),
        loading: RwSignal::new(false),
        loading_found: RwSignal::new(false),
        deleting: RwSignal::new(None),
        installing: RwSignal::new(None),
        supports: RwSignal::new(None),
        version: RwSignal::new(None),
        loader: RwSignal::new("fabric".to_string()),
        config: RwSignal::new(None),
        openings: StoredValue::new(0),
        updates: RwSignal::new(Value::Null),
        checking: RwSignal::new(false),
        changing: RwSignal::new(None),
    };
    // Files can only be switched or replaced while the server is stopped.
    let running = Memo::new(move |_| {
        let name = a.server.get_value();
        app.servers.with(|all| all.iter().any(|s| s.id == name && s.status != "STOPPED"))
    });
    let search = RwSignal::new(String::new());
    let limit = RwSignal::new(200usize);
    let delete_target = RwSignal::new(None::<String>);
    let show_install = RwSignal::new(false);

    spawn_local(a.check_support());
    let supported = Memo::new(move |_| a.supports.get() == Some(true));
    let unsupported = Memo::new(move |_| a.supports.get() == Some(false));
    Effect::new(move |_| {
        if supported.get() {
            spawn_local(a.load());
        }
    });
    let loader = Memo::new(move |_| a.loader.get());
    Effect::new(move |_| {
        let (open, ok, limit, loader) = (show_install.get(), supported.get(), limit.get(), loader.get());
        if !open || !ok {
            return;
        }
        let command = a.pick("get_modrinth_plugins", "get_modrinth_mods");
        let args = json!({ "minecraftVersion": a.version.get_untracked(), "loader": loader, "limit": limit });
        a.loading_found.set(true);
        spawn_local(async move {
            if let Ok(list) = api::call::<Vec<Value>>(command, args).await {
                a.found.try_set(list);
            }
            a.loading_found.try_set(false);
        });
    });

    let filtered = Memo::new(move |_| {
        let keys: Vec<String> = a.installed.with(|all| all.iter().map(|p| normalize(&field(p, "name"))).collect());
        let query = search.get();
        let any = query.trim().is_empty();
        let query = query.to_lowercase();
        // Paged results can repeat a project, and the list needs each id once.
        let mut seen = std::collections::HashSet::new();
        a.found.with(|all| {
            all.iter()
                .filter(|p| seen.insert(field(p, "project_id")))
                .filter(|p| !keys.contains(&normalize(&field(p, "title"))) && !keys.contains(&normalize(&field(p, "slug"))))
                .filter(|p| any || ["title", "description", "slug"].iter().any(|k| field(p, k).to_lowercase().contains(&query)))
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    // 0 loading, 1 nothing found, 2 the list.
    let found_state = Memo::new(move |_| match a.found.with(Vec::is_empty) {
        true if a.loading_found.get() => 0,
        true => 1,
        false => 2,
    });
    let blank_search = Memo::new(move |_| search.with(|s| s.trim().is_empty()));
    let item_icon = a.pick("🔌", "📦");

    let installed_list = move || {
        if a.loading.get() {
            view! {
                <div class="text-center py-8">
                    <div class="text-text-muted font-mono text-sm">{a.pick("Loading plugins...", "Loading mods...")}</div>
                </div>
            }.into_any()
        } else if a.installed.with(Vec::is_empty) {
            view! {
                <div class="system-card p-8 text-center">
                    <div class="text-3xl mb-3 opacity-20">{item_icon}</div>
                    <h4 class="text-md font-semibold text-text-primary font-mono mb-2">{a.pick("No plugins installed", "No mods installed")}</h4>
                    <p class="text-text-muted font-mono text-sm">
                        {a.pick("Plugins will appear here once you add them to the plugins folder", "Mods will appear here once you add them to the mods folder")}
                    </p>
                </div>
            }.into_any()
        } else {
            view! {
                <div class="space-y-3">
                    {a.installed.get().into_iter().map(|item| {
                        let name = field(&item, "name");
                        let size = format_size(item["size"].as_f64().unwrap_or(0.0));
                        let date = format_date(&field(&item, "modified"));
                        let own = StoredValue::new(name.clone());
                        let busy = move || a.deleting.with(|d| d.as_deref() == Some(own.get_value().as_str()));
                        let enabled = item["enabled"] != false;
                        let version = item["version"].as_str().map(|v| format!("Version: {v}"));
                        let description = item["description"].as_str().map(String::from);
                        let locked = move || running.get() || a.changing.with(Option::is_some);
                        let known = move || a.updates.with(|u| u[own.get_value().as_str()].clone());
                        let status = move || match known()["state"].as_str() {
                            Some("update") => format!("Version {} is available", field(&known(), "version")),
                            Some("current") => "Up to date".to_string(),
                            Some("unknown") => "Not from Modrinth: no update check".to_string(),
                            _ => String::new(),
                        };
                        view! {
                            <div class="system-card p-4 fade-in">
                                <div class="flex items-center justify-between flex-wrap gap-3">
                                    <div class="flex-1 min-w-0">
                                        <div class="flex items-center gap-3 mb-2">
                                            <span class="text-2xl">{item_icon}</span>
                                            <h4 class="text-lg font-semibold text-text-primary font-mono truncate">{name}</h4>
                                        </div>
                                        {description.map(|d| view! { <p class="text-sm text-text-secondary font-mono line-clamp-2 mb-2 ml-11">{d}</p> })}
                                        <div class="flex items-center flex-wrap gap-4 text-sm text-text-secondary font-mono ml-11">
                                            {version.map(|v| view! { <span>{v}</span> })}
                                            <span>"Size: "{size}</span>
                                            <span>"Modified: "{date}</span>
                                            {(!enabled).then(|| view! { <span class="text-yellow-400">"Disabled"</span> })}
                                            <span class="text-accent">{status}</span>
                                        </div>
                                    </div>
                                    <div class="flex items-center gap-2">
                                        {move || (known()["state"] == "update").then(|| view! {
                                            <button disabled=locked on:click=move |_| a.change(app, own.get_value(), None)
                                                class="btn-primary text-xs px-3 py-2 press disabled:opacity-50">"Update"</button>
                                        })}
                                        <button disabled=locked on:click=move |_| a.change(app, own.get_value(), Some(!enabled))
                                            class="btn-secondary text-xs px-3 py-2 press disabled:opacity-50">{if enabled { "Disable" } else { "Enable" }}</button>
                                        <button on:click=move |_| a.open_config(own.get_value()) class="btn-secondary text-xs px-3 py-2 press">"Config"</button>
                                        <button on:click=move |_| delete_target.set(Some(own.get_value())) disabled=busy
                                            class=move || if busy() { "btn-secondary text-xs px-4 py-2 disabled:opacity-50" } else { "btn-secondary text-xs px-4 py-2 disabled:opacity-50 press" }>
                                            {move || if busy() { "Deleting..." } else { "Delete" }}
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

    let card = move |project: Value| {
        let name = field(&project, "title");
        let icon = field(&project, "icon_url");
        let downloads: String = js_sys::Number::from(project["downloads"].as_f64().unwrap_or(0.0)).to_locale_string("default").into();
        let link = format!("https://modrinth.com/{}/{}", a.pick("plugin", "mod"), field(&project, "slug"));
        let own = StoredValue::new((field(&project, "project_id"), name.clone()));
        let busy = move || a.installing.with(|i| i.as_deref() == Some(own.get_value().0.as_str()));
        let alt = name.clone();
        view! {
            <div class="system-card p-4 fade-in">
                <div class="flex items-center gap-4">
                    {(!icon.is_empty()).then(|| view! {
                        <img src=icon alt=alt class="w-12 h-12 rounded"
                            on:error=move |e| {
                                if let Some(target) = e.target() {
                                    let _ = target.unchecked_into::<web_sys::Element>().set_attribute("style", "display: none");
                                }
                            } />
                    })}
                    <div class="flex-1 min-w-0">
                        <h4 class="text-lg font-semibold text-text-primary font-mono truncate mb-1">{name}</h4>
                        <p class="text-sm text-text-secondary font-mono line-clamp-2 mb-2">{field(&project, "description")}</p>
                        <div class="flex items-center gap-4 text-xs text-text-muted font-mono">
                            <span>"Downloads: "{downloads}</span>
                            <a href=link target="_blank" rel="noopener noreferrer" class="text-accent hover:underline">"View on Modrinth →"</a>
                        </div>
                    </div>
                    <button on:click=move |_| { let (id, title) = own.get_value(); a.install(app, id, title) }
                        disabled=move || busy() || a.version.with(Option::is_none)
                        class=move || format!("btn-primary text-xs px-4 py-2 disabled:opacity-50 disabled:cursor-not-allowed whitespace-nowrap{}", if busy() { "" } else { " press" })>
                        {move || if busy() { "Installing..." } else { "Install" }}
                    </button>
                </div>
            </div>
        }
    };

    let more = move || if a.loading_found.get() {
        view! {
            <div class="text-text-muted font-mono text-sm py-2 flex items-center gap-2">
                <span class="h-4 w-4 rounded-full border-2 border-accent border-t-transparent animate-spin"></span>
                "Loading more..."
            </div>
        }.into_any()
    } else if a.found.with(Vec::len) >= limit.get() {
        view! {
            <button on:click=move |_| limit.update(|l| *l += 200) class="btn-secondary text-xs px-4 py-2 press">"Load more"</button>
        }.into_any()
    } else {
        ().into_any()
    };

    let found_list = move || match found_state.get() {
        0 => view! {
            <div class="text-center py-12">
                <div class="text-text-muted font-mono text-sm">{a.pick("Loading plugins from Modrinth...", "Loading mods from Modrinth...")}</div>
                <div class="text-xs text-text-muted font-mono mt-2">"This may take a moment"</div>
            </div>
        }.into_any(),
        1 => view! {
            <div class="system-card p-8 text-center">
                <div class="text-3xl mb-3 opacity-20">"📦"</div>
                <h4 class="text-md font-semibold text-text-primary font-mono mb-2">{a.pick("No plugins found", "No mods found")}</h4>
                <p class="text-text-muted font-mono text-sm">
                    {move || match a.version.get() {
                        Some(version) if a.mods => format!("No {} mods found for Minecraft {version}", a.loader.get()),
                        Some(version) => format!("No plugins found for Minecraft {version}"),
                        None => "Unable to determine Minecraft version".to_string(),
                    }}
                </p>
            </div>
        }.into_any(),
        _ => view! {
            <div class="space-y-3">
                <For each=move || filtered.get() key=|p| field(p, "project_id") children=card />
                {move || (filtered.with(Vec::is_empty) && !blank_search.get()).then(|| view! {
                    <div class="system-card p-8 text-center">
                        <div class="text-3xl mb-3 opacity-20">"🔍"</div>
                        <h4 class="text-md font-semibold text-text-primary font-mono mb-2">"No results found"</h4>
                        <p class="text-text-muted font-mono text-sm">
                            {move || format!("No {} match \"{}\"", a.pick("plugins", "mods"), search.get())}
                        </p>
                    </div>
                })}
                {move || blank_search.get().then(|| view! { <div class="flex justify-center pt-2">{more}</div> })}
            </div>
        }.into_any(),
    };

    let install_modal = move || view! {
        <div class="fixed inset-0 z-50 flex items-center justify-center bg-background/80 backdrop-blur-sm p-6">
            <div class="system-card w-full max-w-4xl max-h-[90vh] overflow-hidden flex flex-col bg-background border border-border rounded-lg shadow-xl">
                <div class="flex items-center justify-between border-b border-border bg-background-secondary px-4 py-3 flex-shrink-0">
                    <h3 class="text-lg font-semibold text-text-primary font-mono">
                        {move || if a.mods { format!("Install mods from Modrinth ({})", a.loader.get()) } else { "Install plugins from Modrinth".to_string() }}
                    </h3>
                    <button on:click=move |_| show_install.set(false) class="btn-secondary text-xs px-3 py-2 press">"Close"</button>
                </div>
                <div class="p-4 flex-shrink-0">
                    <input type="text" prop:value=move || search.get() on:input=move |e| search.set(event_target_value(&e))
                        placeholder=a.pick("Search plugins by name, description...", "Search mods by name, description...")
                        class="w-full bg-background border border-border px-4 py-2 text-text-primary font-mono text-sm focus:outline-none focus:border-accent/50 rounded transition-colors" />
                </div>
                <div class="flex-1 min-h-0 overflow-y-auto p-4 pt-0 custom-scrollbar">{found_list}</div>
            </div>
        </div>
    };

    let config_modal = move || a.config.get().map(|(_, path)| view! {
        <div class="fixed inset-0 z-50 flex items-center justify-center bg-background/80 backdrop-blur-sm p-6">
            <div class="system-card w-full max-w-5xl h-[80vh] overflow-hidden relative flex flex-col">
                <div class="flex items-center justify-between border-b border-border bg-background-secondary px-4 py-3">
                    <div class="text-sm font-mono text-text-secondary">{a.pick("Plugin Config: ", "Config: ")}{path.clone()}</div>
                    <button on:click=move |_| a.config.set(None) class="btn-secondary text-xs px-3 py-1 press">"Close"</button>
                </div>
                <div class="flex-1 min-h-0"><FileEditor server_name=a.server.get_value() initial_path=path /></div>
            </div>
        </div>
    });

    let delete_modal = move || delete_target.get().map(|target| {
        let shown = target.clone();
        view! {
            <div class="fixed inset-0 z-50 flex items-center justify-center bg-background/80 backdrop-blur-sm p-6">
                <div class="system-card w-full max-w-md p-6">
                    <div class="text-lg font-semibold text-text-primary font-mono mb-2">{a.pick("Delete plugin?", "Delete mod?")}</div>
                    <p class="text-text-secondary font-mono text-sm mb-6">"Are you sure you want to delete "{shown}"?"</p>
                    <div class="flex justify-end gap-3">
                        <button on:click=move |_| delete_target.set(None) class="btn-secondary text-xs px-4 py-2 press">"Cancel"</button>
                        <button on:click=move |_| {
                                delete_target.set(None);
                                a.delete(app, target.clone());
                            }
                            class="btn-primary text-xs px-4 py-2 press">"Delete"</button>
                    </div>
                </div>
            </div>
        }
    });

    move || if unsupported.get() {
        view! {
            <div class="h-full overflow-y-auto p-8 custom-scrollbar">
                <div class="max-w-4xl mx-auto">
                    <div class="system-card p-12 text-center">
                        <div class="text-4xl mb-4 opacity-20">"🚫"</div>
                        <h3 class="text-lg font-semibold text-text-primary font-mono mb-2">{a.pick("Plugins not supported", "Mods not supported")}</h3>
                        <p class="text-text-muted font-mono text-sm">
                            {a.pick(
                                "This server type does not support plugins. Only Paper, Spigot, Purpur, Waterfall, and BungeeCord servers support plugins.",
                                "This server type does not support mods. Only Fabric and Forge servers support mods.",
                            )}
                        </p>
                    </div>
                </div>
            </div>
        }.into_any()
    } else {
        view! {
            <div class="h-full overflow-y-auto p-8 custom-scrollbar">
                <div class="max-w-4xl mx-auto">
                    <div class="mb-6">
                        <h2 class="text-xl font-semibold text-text-primary font-mono mb-2">{a.pick("Plugin Manager", "Mod Manager")}</h2>
                        <p class="text-text-secondary font-mono text-sm">{a.pick("Manage your server plugins", "Manage your server mods")}</p>
                        {move || running.get().then(|| view! { <p class="text-text-muted font-mono text-xs mt-2">"Stop the server to disable, enable or update."</p> })}
                    </div>
                    <div>
                        <div class="flex items-center justify-between mb-4">
                            <h3 class="text-lg font-semibold text-text-primary font-mono">{a.pick("Installed Plugins", "Installed Mods")}</h3>
                            <div class="flex items-center gap-2">
                                <button on:click=move |_| a.check_updates(app)
                                    disabled=move || a.checking.get() || a.installed.with(Vec::is_empty)
                                    class="btn-secondary text-sm px-4 py-2 press disabled:opacity-50">
                                    {move || if a.checking.get() { "Checking..." } else { "Check for updates" }}
                                </button>
                                <button on:click=move |_| show_install.set(true) class="btn-primary text-sm px-4 py-2 press">
                                    {a.pick("Install plugins", "Install mods")}
                                </button>
                            </div>
                        </div>
                        {installed_list}
                    </div>
                </div>
                {move || show_install.get().then(install_modal)}
                {config_modal}
                {delete_modal}
            </div>
        }.into_any()
    }
}

#[component]
pub fn PluginManager(server_name: String) -> impl IntoView {
    view! { <AddonManager server_name=server_name mods=false /> }
}
