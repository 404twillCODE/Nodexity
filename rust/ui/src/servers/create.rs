//! The create / import dialog: its state and what its buttons do. Markup is in `create_view`.
//! Work carries on if the dialog is removed, so everything after an `await` uses `try_` access.
use crate::javafit;
use crate::{api, state::{use_app, App}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
pub enum Preset {
    PaperPlugins,
    Vanilla,
    JavaBedrock,
}

const NO_VERSIONS: &str = "Failed to load versions. Please check your internet connection and try again.";

#[derive(Clone, Copy)]
pub struct Dialog {
    pub app: App,
    pub creating: RwSignal<bool>,
    pub open: RwSignal<bool>,
    pub import_flow: RwSignal<bool>,
    pub preset_flow: RwSignal<bool>,
    pub import_path: RwSignal<Option<String>>,
    pub import_name: RwSignal<String>,
    pub name: RwSignal<String>,
    pub kind: RwSignal<&'static str>,
    pub version: RwSignal<Option<String>>,
    pub versions: RwSignal<Vec<String>>,
    pub loading_versions: RwSignal<bool>,
    pub jar: RwSignal<Option<String>>,
    pub ram: RwSignal<u32>,
    pub max_ram: RwSignal<u32>,
    pub port: RwSignal<u32>,
    pub step: RwSignal<u8>,
    pub port_message: RwSignal<Option<String>>,
    port_auto_applied: RwSignal<bool>,
    pub status: RwSignal<String>,
    pub auto_start: RwSignal<bool>,
    settings: RwSignal<Value>,
    pub error: RwSignal<Option<String>>,
    pub warning: RwSignal<Option<String>>,
    pub preset: RwSignal<Preset>,
    pub preset_version: RwSignal<Option<String>>,
    pub preset_versions: RwSignal<Vec<String>>,
    pub preset_needs: RwSignal<javafit::Needs>,
    pub needs: RwSignal<javafit::Needs>,
    pub preset_loading: RwSignal<bool>,
    pub preset_error: RwSignal<Option<String>>,
}

async fn fetch_versions(kind: &str) -> Result<Vec<String>, String> {
    api::call("get_versions", json!({ "kind": kind })).await
}

fn message_or(result: &Value, fallback: &str) -> String {
    result["error"].as_str().filter(|e| !e.is_empty()).unwrap_or(fallback).to_string()
}

impl Dialog {
    fn new(app: App) -> Self {
        Self {
            app,
            creating: RwSignal::new(false),
            open: RwSignal::new(false),
            import_flow: RwSignal::new(false),
            preset_flow: RwSignal::new(false),
            import_path: RwSignal::new(None),
            import_name: RwSignal::new(String::new()),
            name: RwSignal::new(String::new()),
            kind: RwSignal::new("paper"),
            version: RwSignal::new(None),
            versions: RwSignal::new(Vec::new()),
            loading_versions: RwSignal::new(false),
            jar: RwSignal::new(None),
            ram: RwSignal::new(4),
            max_ram: RwSignal::new(16),
            port: RwSignal::new(25565),
            step: RwSignal::new(0),
            port_message: RwSignal::new(None),
            port_auto_applied: RwSignal::new(false),
            status: RwSignal::new("Creating server files...".into()),
            auto_start: RwSignal::new(true),
            settings: RwSignal::new(Value::Null),
            error: RwSignal::new(None),
            warning: RwSignal::new(None),
            preset: RwSignal::new(Preset::PaperPlugins),
            preset_version: RwSignal::new(None),
            preset_versions: RwSignal::new(Vec::new()),
            preset_needs: RwSignal::new(Default::default()),
            needs: RwSignal::new(Default::default()),
            preset_loading: RwSignal::new(false),
            preset_error: RwSignal::new(None),
        }
    }

    fn default_of(self, key: &str, fallback: u32) -> u32 {
        self.settings
            .try_with_untracked(|s| s[key].as_f64())
            .flatten()
            .filter(|v| *v >= 1.0)
            .map_or(fallback, |v| v as u32)
    }

    fn load_settings(self) {
        spawn_local(async move {
            let loaded = async {
                let settings = api::call::<Value>("get_app_settings", json!({})).await?;
                self.settings.try_set(settings);
                self.ram.try_set(self.default_of("defaultRAM", 4));
                self.port.try_set(self.default_of("defaultPort", 25565));
                let info = api::call::<Value>("get_system_info", json!({})).await?;
                let total = info["memory"]["totalGB"].as_f64().ok_or("no memory size")?;
                self.max_ram.try_set(((total * 0.8).floor() as u32).max(4));
                Ok::<(), String>(())
            };
            if let Err(e) = loaded.await {
                leptos::logging::error!("Failed to load settings: {e}");
                self.max_ram.try_set(16);
            }
        });
    }

    fn load_versions(self) {
        let Some(kind) = self.kind.try_get_untracked() else { return };
        if kind == "manual" {
            self.versions.set(Vec::new());
            self.loading_versions.set(false);
            return;
        }
        self.loading_versions.set(true);
        spawn_local(async move {
            match fetch_versions(kind).await {
                // Newest first, so the first one is selected.
                Ok(list) if !list.is_empty() => {
                    let needs = javafit::needs(kind, &list).await;
                    if self.version.try_get_untracked() == Some(None) {
                        self.version.try_set(javafit::best(&list, &needs));
                    }
                    self.needs.try_set(needs);
                    self.versions.try_set(list);
                }
                _ => {
                    self.error.try_set(Some(NO_VERSIONS.into()));
                }
            }
            self.loading_versions.try_set(false);
        });
    }

    pub fn load_preset_versions(self) {
        let Some(preset) = self.preset.try_get_untracked() else { return };
        self.preset_loading.set(true);
        self.preset_error.set(None);
        // Paper + Plugins and Java + Bedrock both build on Paper.
        let kind = if preset == Preset::Vanilla { "vanilla" } else { "paper" };
        spawn_local(async move {
            match fetch_versions(kind).await {
                Ok(list) => {
                    let needs = javafit::needs(kind, &list).await;
                    self.preset_version.try_set(javafit::best(&list, &needs));
                    self.preset_needs.try_set(needs);
                    self.preset_versions.try_set(list);
                }
                Err(_) => {
                    self.preset_versions.try_set(Vec::new());
                    self.preset_version.try_set(None);
                    self.preset_error.try_set(Some("Failed to load preset versions. Please check your internet connection and try again.".into()));
                }
            }
            self.preset_loading.try_set(false);
        });
    }

    fn check_port(self) {
        let Some(port) = self.port.try_get_untracked() else { return };
        if !(1024..=65535).contains(&port) {
            return;
        }
        let applied = self.port_auto_applied.get_untracked();
        spawn_local(async move {
            match api::call::<Option<u32>>("find_available_port", json!({ "startPort": port })).await {
                Ok(Some(free)) if free != 0 && free != port => {
                    self.port.try_set(free);
                    self.port_message.try_set(Some(format!("Port {port} is in use. Switched to {free}.")));
                    self.port_auto_applied.try_set(true);
                }
                Ok(_) => {
                    if !applied {
                        self.port_message.try_set(None);
                    }
                }
                Err(e) => leptos::logging::error!("Failed to check port availability: {e}"),
            }
        });
    }

    /// Everything that reacts to a change rather than to a click.
    fn watch(self) {
        let open = Memo::new(move |_| self.open.get());
        let kind = Memo::new(move |_| self.kind.get());
        let port = Memo::new(move |_| self.port.get());
        let step = Memo::new(move |_| self.step.get());
        let applied = Memo::new(move |_| self.port_auto_applied.get());
        let preset = Memo::new(move |_| self.preset.get());
        let preset_open = Memo::new(move |_| self.open.get() && self.preset_flow.get());

        Effect::new(move |_| {
            if open.get() && self.versions.with_untracked(Vec::is_empty) && !self.loading_versions.get_untracked() {
                self.load_versions();
            }
        });
        // A different server type needs its own versions and note.
        Effect::new(move |previous: Option<()>| {
            let kind = kind.get();
            if previous.is_none() || !self.open.get_untracked() {
                return;
            }
            self.version.set(None);
            self.versions.set(Vec::new());
            self.error.set(None);
            self.load_versions();
            self.warning.set(match kind {
                "spigot" => Some("Spigot requires BuildTools for newer versions. Older versions may be available for direct download.".into()),
                "forge" => Some("Forge installation may require manual setup. We will attempt automatic download, but you may need to use the installer from files.minecraftforge.net".into()),
                "bungeecord" => Some("BungeeCord downloads may be limited. If download fails, please download manually from spigotmc.org/wiki/bungeecord".into()),
                _ => None,
            });
        });

        // Debounced port check while the dialog is open.
        Effect::new(move |previous: Option<Option<TimeoutHandle>>| {
            port.track();
            applied.track();
            if let Some(Some(old)) = previous {
                old.clear();
            }
            open.get()
                .then(|| set_timeout_with_handle(move || self.check_port(), Duration::from_millis(250)).ok())
                .flatten()
        });
        Effect::new(move |_| {
            port.track();
            applied.track();
            if open.get() && step.get() == 2 {
                self.check_port();
            }
        });
        Effect::new(move |_| {
            preset.track();
            if preset_open.get() {
                self.load_preset_versions();
            }
        });
    }

    pub fn show(self) {
        self.load_settings();
        self.open.set(true);
        self.preset_flow.set(true);
        self.import_flow.set(false);
        self.step.set(0);
        self.error.set(None);
        self.warning.set(None);
        self.port_message.set(None);
        self.port_auto_applied.set(false);
    }

    /// The form fields a finished or cancelled creation puts back.
    fn reset_form(self) {
        self.name.try_set(String::new());
        self.kind.try_set("paper");
        self.version.try_set(None);
        self.jar.try_set(None);
        self.ram.try_set(self.default_of("defaultRAM", 4));
        self.port.try_set(self.default_of("defaultPort", 25565));
        self.step.try_set(0);
        self.error.try_set(None);
        self.warning.try_set(None);
        self.port_message.try_set(None);
        self.port_auto_applied.try_set(false);
        self.auto_start.try_set(true);
    }

    fn reset_preset(self) {
        self.preset_error.try_set(None);
        self.preset.try_set(Preset::PaperPlugins);
        self.preset_version.try_set(None);
        self.preset_versions.try_set(Vec::new());
    }

    pub fn cancel(self) {
        self.open.set(false);
        self.import_flow.set(false);
        self.preset_flow.set(false);
        self.import_path.set(None);
        self.import_name.set(String::new());
        self.reset_form();
        self.reset_preset();
    }

    /// The user typed a port: drop the automatic change and its note.
    pub fn port_typed(self, port: u32) {
        self.port_auto_applied.set(false);
        self.port_message.set(None);
        self.port.set(port);
    }

    pub fn select_type(self, kind: &'static str) {
        if self.creating.get_untracked() {
            return;
        }
        self.kind.set(kind);
        self.version.set(None);
        self.jar.set(None);
    }

    pub fn select_jar(self) {
        spawn_local(async move {
            match api::call::<Value>("select_jar_file", json!({})).await {
                Ok(result) => {
                    if let (true, Some(path)) = (result["success"] == true, result["path"].as_str()) {
                        self.jar.try_set(Some(path.to_string()));
                    }
                }
                Err(e) => {
                    leptos::logging::error!("Failed to select jar file: {e}");
                    self.error.try_set(Some("Failed to select JAR file.".into()));
                }
            }
        });
    }

    async fn create_server(self, name: &str, kind: &str, version: Option<String>, ram: u32, port: u32, jar: Option<String>) -> Value {
        let result = api::reply("create_server", json!({
            "serverName": name, "serverType": kind, "version": version, "ramGb": ram,
            "port": port, "manualJarPath": jar, "displayName": name,
        })).await;
        if result["success"] == true {
            self.app.refresh_servers().await;
        }
        result
    }

    async fn start_server(self, name: &str, ram: u32) -> Result<(), String> {
        self.status.try_set("Starting server...".into());
        let result = self.app.server_action("start_server", name.to_string(), Some(ram.into())).await;
        if result["success"] == true { Ok(()) } else { Err(message_or(&result, "Server created, but failed to start.")) }
    }

    fn chosen_ram(self) -> u32 {
        match self.ram.get_untracked() {
            0 => self.default_of("defaultRAM", 4),
            ram => ram,
        }
    }

    pub fn create(self) {
        let name = self.name.get_untracked().trim().to_string();
        let kind = self.kind.get_untracked();
        let version = self.version.get_untracked();
        let jar = self.jar.get_untracked();
        let port = self.port.get_untracked();
        let problem = if name.is_empty() {
            Some("Please enter a server name.")
        } else if kind == "manual" && jar.is_none() {
            Some("Please select a JAR file.")
        } else if kind != "manual" && version.is_none() {
            Some("Please select a version.")
        } else if !(1024..=65535).contains(&port) {
            Some("Please enter a valid port (1024-65535).")
        } else {
            None
        };
        if let Some(problem) = problem {
            self.error.set(Some(problem.into()));
            return;
        }
        let ram = self.chosen_ram();
        let auto_start = self.auto_start.get_untracked();
        self.status.set(if kind == "manual" { "Copying server files..." } else { "Creating server files..." }.into());
        self.creating.set(true);
        spawn_local(async move {
            let result = self.create_server(&name, kind, version, ram, port, jar).await;
            if result["success"] == true {
                let started = if auto_start { self.start_server(&name, ram).await } else { Ok(()) };
                match started {
                    Ok(()) => {
                        self.open.try_set(false);
                        self.reset_form();
                    }
                    Err(e) => {
                        self.error.try_set(Some(e));
                    }
                }
            } else {
                let message = message_or(&result, "Unknown error");
                let link = match kind {
                    "spigot" if message.contains("BuildTools") => Some("Download BuildTools: https://www.spigotmc.org/wiki/buildtools/"),
                    "forge" if message.contains("installer") => Some("Download Forge Installer: https://files.minecraftforge.net/"),
                    "bungeecord" if message.contains("download") => Some("Download BungeeCord: https://www.spigotmc.org/wiki/bungeecord/"),
                    _ => None,
                };
                self.error.try_set(Some(message));
                if let Some(link) = link {
                    self.warning.try_set(Some(link.into()));
                }
            }
            self.status.try_set("Creating server files...".into());
            self.creating.try_set(false);
        });
    }

    pub fn create_preset(self) {
        let name = self.name.get_untracked().trim().to_string();
        let port = self.port.get_untracked();
        if name.is_empty() {
            self.preset_error.set(Some("Please enter a server name.".into()));
            return;
        }
        if !(1024..=65535).contains(&port) {
            self.preset_error.set(Some("Please enter a valid port (1024-65535).".into()));
            return;
        }
        let preset = self.preset.get_untracked();
        let version = self.preset_version.get_untracked();
        let ram = self.chosen_ram();
        let auto_start = self.auto_start.get_untracked();
        self.error.set(None);
        self.warning.set(None);
        self.preset_error.set(None);
        self.status.set("Creating preset server...".into());
        self.creating.set(true);
        spawn_local(async move {
            match self.run_preset(name, preset, version, ram, port, auto_start).await {
                Ok(()) => {
                    self.app.refresh_servers().await;
                    self.open.try_set(false);
                    self.preset_flow.try_set(false);
                    self.reset_form();
                    self.reset_preset();
                }
                Err(e) => {
                    self.preset_error.try_set(Some(e));
                }
            }
            self.status.try_set("Creating server files...".into());
            self.creating.try_set(false);
        });
    }

    async fn run_preset(self, name: String, preset: Preset, version: Option<String>, ram: u32, port: u32, auto_start: bool) -> Result<(), String> {
        let base = if preset == Preset::Vanilla { "vanilla" } else { "paper" };
        let version = match version {
            Some(v) => v,
            None => fetch_versions(base).await?.into_iter().next().ok_or("Could not resolve a server version for this preset.")?,
        };
        self.status.try_set("Downloading server jar...".into());
        let created = self.create_server(&name, base, Some(version.clone()), ram, port, None).await;
        if created["success"] != true {
            return Err(message_or(&created, "Failed to create the server."));
        }
        if preset == Preset::PaperPlugins {
            self.status.try_set("Installing EssentialsX...".into());
            let result = api::call::<Value>("install_essentials", json!({ "serverName": name })).await?;
            if result["success"] != true {
                leptos::logging::warn!("Could not install EssentialsX: {}", result["error"]);
            }
            for (id, title) in [("luckperms", "LuckPerms"), ("worldedit", "WorldEdit"), ("chunky", "Chunky")] {
                self.status.try_set(format!("Installing {title}..."));
                let args = json!({ "serverName": name, "projectId": id, "minecraftVersion": version });
                let result = api::call::<Value>("install_modrinth_plugin", args).await?;
                if result["success"] != true {
                    leptos::logging::warn!("Could not install {title}: {}", result["error"]);
                }
            }
        } else if preset == Preset::JavaBedrock {
            self.status.try_set("Installing Geyser & Floodgate...".into());
            let args = json!({ "serverName": name, "serverPort": port });
            let result = api::call::<Value>("install_geyser_floodgate", args).await?;
            if result["success"] != true {
                return Err(message_or(&result, "Failed to install Geyser/Floodgate."));
            }
        }
        if auto_start {
            self.start_server(&name, ram).await?;
        }
        Ok(())
    }

    pub fn choose_import_folder(self) {
        self.error.set(None);
        spawn_local(async move {
            let args = json!({ "options": { "title": "Select server folder to import" } });
            match api::call::<Value>("show_folder_dialog", args).await {
                Ok(result) => {
                    if let (true, Some(path)) = (result["success"] == true, result["path"].as_str()) {
                        let folder = path.split(['/', '\\']).filter(|p| !p.is_empty()).last().unwrap_or("imported").to_string();
                        self.import_path.try_set(Some(path.to_string()));
                        self.import_name.try_set(folder);
                    }
                }
                Err(_) => {
                    self.error.try_set(Some("Failed to open folder dialog.".into()));
                }
            }
        });
    }

    pub fn import(self) {
        let Some(path) = self.import_path.get_untracked() else { return };
        let name = self.import_name.get_untracked().trim().to_string();
        let name = if name.is_empty() { "imported".to_string() } else { name };
        self.error.set(None);
        self.status.set("Importing server...".into());
        self.creating.set(true);
        spawn_local(async move {
            let result = api::reply("import_server", json!({ "sourceFolderPath": path, "serverName": name })).await;
            if result["success"] == true {
                self.app.refresh_servers().await;
                self.open.try_set(false);
                self.import_flow.try_set(false);
                self.import_path.try_set(None);
                self.import_name.try_set(String::new());
                self.step.try_set(0);
            } else {
                self.error.try_set(Some(message_or(&result, "Import failed.")));
            }
            self.creating.try_set(false);
        });
    }
}

#[component]
pub fn CreateServerButton(
    /// Drawn as the "New" tile of the side rail.
    #[prop(optional)] rail: bool,
) -> impl IntoView {
    let dialog = Dialog::new(use_app());
    dialog.load_settings();
    dialog.watch();
    let open = Memo::new(move |_| dialog.open.get());
    move || {
        if open.get() {
            super::create_view::modal(dialog).into_any()
        } else if rail {
            view! {
                <button type="button" class="rail-item rail-new" title="Create server" on:click=move |_| dialog.show()>
                    <span class="rail-plus" aria-hidden="true">"＋"</span><span>"New"</span>
                </button>
            }.into_any()
        } else {
            view! { <button class="btn-primary press" on:click=move |_| dialog.show()>"Create server"</button> }.into_any()
        }
    }
}
