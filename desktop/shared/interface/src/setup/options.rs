//! The setup wizard.
use crate::javafit;
use super::SetupProgress;
use crate::{api, parts::ToggleSwitch};
use leptos::{html, logging, prelude::*, task::spawn_local};
use serde_json::{json, Value};
use std::time::Duration;
use wasm_bindgen_futures::JsFuture;

struct Step {
    label: &'static str,
    title: &'static str,
    description: &'static str,
    detail: &'static str,
}

const STEPS: [Step; 5] = [
    Step { label: "Storage", title: "A home for your servers", description: "Choose where Nodexity keeps your server files, worlds, and plugins.", detail: "Folders & files" },
    Step { label: "Server defaults", title: "Start with the right defaults", description: "Set a starting point for new servers. You can fine-tune each one later.", detail: "Memory & backups" },
    Step { label: "Your first server", title: "Make it yours", description: "Pick a ready-made setup, or start with an empty dashboard.", detail: "Optional quick start" },
    Step { label: "App preferences", title: "Settle into your workflow", description: "A few small choices to make Nodexity feel at home on your desktop.", detail: "Startup & background" },
    Step { label: "Notifications", title: "Stay in the loop", description: "Choose which updates matter to you. Then you’re ready to go.", detail: "Alerts & updates" },
];

/// Value, label, description, badge.
const PRESETS: [(&str, &str, &str, &str); 3] = [
    ("paper_plugins", "Paper + Plugins", "EssentialsX, LuckPerms, WorldEdit & Chunky", "POPULAR"),
    ("vanilla", "Vanilla", "The original Minecraft experience", ""),
    ("java_bedrock", "Java + Bedrock", "Play together with Geyser & Floodgate", "CROSSPLAY"),
];

const FALLBACK_NAME: &str = "My First Server";
const GENERIC_ERROR: &str = "Setup couldn’t finish. Please try again.";

fn setup_icon(kind: usize) -> impl IntoView {
    let shape = match kind {
        0 => view! { <path d="M3 7V5a2 2 0 0 1 2-2h5l3 3h6a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Zm0 1h18" /> }.into_any(),
        1 => view! { <path d="M4 6h16M4 12h16M4 18h16" /><circle cx="8" cy="6" r="2" fill="currentColor" /><circle cx="16" cy="12" r="2" fill="currentColor" /><circle cx="10" cy="18" r="2" fill="currentColor" /> }.into_any(),
        2 => view! { <path d="m12 3 9 5v9l-9 5-9-5V8Zm0 10v9M3 8l9 5 9-5M7 5l10 6" /> }.into_any(),
        3 => view! { <path d="M12 2v10M6 5a9 9 0 1 0 12 0" /> }.into_any(),
        _ => view! { <path d="M18 8a6 6 0 0 0-12 0c0 7-3 7-3 9h18c0-2-3-2-3-9M9 21h6" /> }.into_any(),
    };
    view! {
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{shape}</svg>
    }
}

fn folder_field(id: &'static str, label: &'static str, value: RwSignal<String>, on_browse: impl Fn() + 'static) -> impl IntoView {
    view! {
        <div class="wizard-folder-field">
            <label for=id>{label}</label>
            <div class="wizard-path-control">
                <span class="wizard-path-icon">{setup_icon(0)}</span>
                <input id=id prop:value=move || value.get() placeholder="Using Nodexity’s default folder" readonly=true
                    title=move || { let v = value.get(); if v.is_empty() { "Using the default folder".to_string() } else { v } } />
                <button type="button" on:click=move |_| on_browse()>"Browse "<span aria-hidden="true">"↗"</span></button>
            </div>
        </div>
    }
}

fn preference_row(title: &'static str, description: &'static str, control: impl IntoView) -> impl IntoView {
    view! { <div class="wizard-preference"><div><h3>{title}</h3><p>{description}</p></div>{control}</div> }
}

fn toggle(value: RwSignal<bool>, label: &'static str) -> impl IntoView {
    view! { <ToggleSwitch checked=value on_change=move |on| value.set(on) label=label /> }
}

fn ram_control(id: &'static str, value: RwSignal<u32>, max: RwSignal<u32>, on_change: impl Fn(u32) + 'static) -> impl IntoView {
    view! {
        <div class="wizard-ram">
            <div class="wizard-field-heading"><label for=id>"Memory allocation"</label><span><strong>{move || value.get()}</strong>" GB"</span></div>
            <input id=id type="range" min="1" max=move || max.get().to_string()
                prop:value=move || { max.track(); value.get().to_string() }
                on:input=move |e| { if let Ok(v) = event_target_value(&e).parse() { on_change(v) } }
                style:background=move || {
                    let filled = (f64::from(value.get()) - 1.0) / f64::from(max.get().saturating_sub(1).max(1)) * 100.0;
                    format!("linear-gradient(to right, #2ef2a2 {filled}%, #2a382f 0)")
                } />
            <div class="wizard-range-labels"><span>"1 GB"</span><span>{move || max.get()}" GB available to allocate"</span></div>
        </div>
    }
}

/// Leading whole number, as the old screen read its number boxes. `None` when there is none.
fn parse_int(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let sign = usize::from(text.starts_with(['-', '+']));
    let digits = text[sign..].chars().take_while(char::is_ascii_digit).count();
    text[..sign + digits].parse().ok()
}

/// `read` turns what was typed into the value kept; the box then shows that value.
fn number_input(
    id: &'static str,
    (min, max): (&'static str, &'static str),
    value: RwSignal<i64>,
    read: impl Fn(Option<i64>) -> i64 + 'static,
) -> impl IntoView {
    view! {
        <input id=id type="number" min=min max=max prop:value=move || value.get().to_string()
            on:input=move |e| {
                let input = event_target::<web_sys::HtmlInputElement>(&e);
                let next = read(parse_int(&input.value()));
                value.set(next);
                if input.value() != next.to_string() {
                    input.set_value(&next.to_string());
                }
            } />
    }
}

async fn sleep(ms: i32) {
    let done = js_sys::Promise::new(&mut |resolve, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    });
    let _ = JsFuture::from(done).await;
}

#[derive(Clone, Copy)]
struct Wizard {
    step: RwSignal<usize>,
    back: RwSignal<bool>,
    validation_error: RwSignal<Option<&'static str>>,
    completing: RwSignal<bool>,
    status: RwSignal<String>,
    servers_path: RwSignal<String>,
    backups_path: RwSignal<String>,
    boot: RwSignal<bool>,
    tray: RwSignal<bool>,
    start_with_system: RwSignal<bool>,
    auto_backup: RwSignal<bool>,
    backup_interval: RwSignal<i64>,
    max_backups: RwSignal<i64>,
    default_ram: RwSignal<u32>,
    default_port: RwSignal<i64>,
    max_ram: RwSignal<u32>,
    preset_enabled: RwSignal<bool>,
    preset_type: RwSignal<&'static str>,
    preset_name: RwSignal<String>,
    preset_version: RwSignal<Option<String>>,
    preset_versions: RwSignal<Vec<String>>,
    preset_needs: RwSignal<javafit::Needs>,
    preset_loading: RwSignal<bool>,
    preset_error: RwSignal<Option<String>>,
    preset_ram: RwSignal<u32>,
    preset_ram_touched: RwSignal<bool>,
    /// Most memory the first server should start with: half of what the computer has.
    safe_ram: RwSignal<u32>,
    preset_start: RwSignal<bool>,
    status_changes: RwSignal<bool>,
    crashes: RwSignal<bool>,
    updates: RwSignal<bool>,
    /// Counts version requests so a late answer for another preset is ignored.
    version_request: StoredValue<u32>,
}

impl Wizard {
    fn new() -> Self {
        Self {
            step: RwSignal::new(0),
            back: RwSignal::new(false),
            validation_error: RwSignal::new(None),
            completing: RwSignal::new(false),
            status: RwSignal::new("Saving setup...".to_string()),
            servers_path: RwSignal::new(String::new()),
            backups_path: RwSignal::new(String::new()),
            boot: RwSignal::new(true),
            tray: RwSignal::new(false),
            start_with_system: RwSignal::new(false),
            auto_backup: RwSignal::new(true),
            backup_interval: RwSignal::new(24),
            max_backups: RwSignal::new(10),
            default_ram: RwSignal::new(4),
            default_port: RwSignal::new(25565),
            max_ram: RwSignal::new(32),
            preset_enabled: RwSignal::new(true),
            preset_type: RwSignal::new("paper_plugins"),
            preset_name: RwSignal::new(String::new()),
            preset_version: RwSignal::new(None),
            preset_versions: RwSignal::new(Vec::new()),
            preset_needs: RwSignal::new(Default::default()),
            preset_loading: RwSignal::new(false),
            preset_error: RwSignal::new(None),
            preset_ram: RwSignal::new(4),
            preset_ram_touched: RwSignal::new(false),
            safe_ram: RwSignal::new(4),
            preset_start: RwSignal::new(true),
            status_changes: RwSignal::new(true),
            crashes: RwSignal::new(true),
            updates: RwSignal::new(true),
            version_request: StoredValue::new(0),
        }
    }

    fn load_system_ram(self) {
        spawn_local(async move {
            match api::call::<Value>("get_system_info", json!({})).await {
                Ok(info) => {
                    // 80% of the total is a safe maximum, but never less than 4 GB.
                    let total = info["memory"]["totalGB"].as_f64().unwrap_or(0.0);
                    self.max_ram.try_set(((total * 0.8).floor() as u32).max(4));
                    // A 6 GB computer given 4 GB for Java froze and lost the server: start at half.
                    if total > 0.0 {
                        let safe = ((total / 2.0).floor() as u32).clamp(2, 4);
                        self.safe_ram.try_set(safe);
                        if !self.preset_ram_touched.get_untracked() { self.preset_ram.update(|r| *r = (*r).min(safe)); }
                    }
                }
                Err(e) => logging::error!("Failed to load system RAM: {e}"),
            }
        });
    }

    fn load_settings(self) {
        spawn_local(async move {
            let settings = match api::call::<Value>("get_app_settings", json!({})).await {
                Ok(settings) => settings,
                Err(e) => return logging::error!("Failed to load settings: {e}"),
            };
            let text = |key: &str| settings[key].as_str().unwrap_or("").to_string();
            let flag = |value: &Value, default: bool| value.as_bool().unwrap_or(default);
            // Zero or missing means the default.
            let number = |key: &str, default: i64| settings[key].as_f64().filter(|n| *n != 0.0).map_or(default, |n| n as i64);
            self.servers_path.try_set(text("serversDirectory"));
            self.backups_path.try_set(text("backupsDirectory"));
            self.boot.try_set(flag(&settings["showBootSequence"], true));
            self.tray.try_set(flag(&settings["minimizeToTray"], false));
            self.start_with_system.try_set(flag(&settings["startWithWindows"], false));
            self.auto_backup.try_set(flag(&settings["autoBackup"], true));
            self.backup_interval.try_set(number("backupInterval", 24));
            self.max_backups.try_set(number("maxBackups", 10));
            self.default_ram.try_set(number("defaultRAM", 4) as u32);
            self.default_port.try_set(number("defaultPort", 25565));
            self.preset_ram.try_set((number("defaultRAM", 4) as u32).min(self.safe_ram.get_untracked()));
            self.status_changes.try_set(flag(&settings["notifications"]["statusChanges"], true));
            self.crashes.try_set(flag(&settings["notifications"]["crashes"], true));
            self.updates.try_set(flag(&settings["notifications"]["updates"], true));
        });
    }

    fn select_folder(self, title: &'static str, path: RwSignal<String>) {
        let options = json!({ "title": title, "defaultPath": path.get_untracked() });
        spawn_local(async move {
            match api::call::<Value>("show_folder_dialog", json!({ "options": options })).await {
                Ok(result) => {
                    if let Some(picked) = result["path"].as_str().filter(|p| result["success"] == true && !p.is_empty()) {
                        path.try_set(picked.to_string());
                    }
                }
                Err(e) => logging::error!("Failed to select folder: {e}"),
            }
        });
    }

    fn load_versions(self) {
        let kind = if self.preset_type.get_untracked() == "vanilla" { "vanilla" } else { "paper" };
        let request = self.version_request.get_value() + 1;
        self.version_request.set_value(request);
        self.preset_loading.set(true);
        self.preset_error.set(None);
        spawn_local(async move {
            let found = api::call::<Vec<String>>("get_versions", json!({ "kind": kind })).await;
            if self.version_request.try_get_value() != Some(request) {
                return;
            }
            match found {
                Ok(versions) => {
                    let needs = javafit::needs(kind, &versions).await;
                    if self.version_request.try_get_value() != Some(request) {
                        return;
                    }
                    let first = javafit::best(&versions, &needs);
                    self.preset_needs.try_set(needs);
                    self.preset_versions.try_set(versions);
                    self.preset_version.try_set(first);
                }
                Err(_) => {
                    self.preset_versions.try_set(Vec::new());
                    self.preset_version.try_set(None);
                    self.preset_error.try_set(Some("Failed to load server versions.".to_string()));
                }
            }
            self.preset_loading.try_set(false);
        });
    }

    fn next_step(self) {
        let port = self.default_port.get_untracked();
        if self.step.get_untracked() == 1 && !(1024..=65535).contains(&port) {
            self.validation_error.set(Some("Choose a port between 1024 and 65535."));
            return;
        }
        self.validation_error.set(None);
        self.back.set(false);
        self.step.update(|s| *s = (*s + 1).min(STEPS.len() - 1));
    }

    fn go_back_to(self, index: usize) {
        self.back.set(true);
        self.validation_error.set(None);
        self.step.set(index);
    }

    fn complete(self, on_complete: Callback<()>) {
        self.completing.set(true);
        self.status.set("Setting up dashboard...".to_string());
        self.preset_error.set(None);
        spawn_local(async move {
            let finished = self.finish_setup().await;
            self.completing.try_set(false);
            match finished {
                Ok(()) => on_complete.run(()),
                Err(message) => {
                    self.preset_error.try_set(Some(message));
                }
            }
        });
    }

    /// The error is what the wizard shows. A backend call that fails outright gives the general message.
    async fn finish_setup(self) -> Result<(), String> {
        async fn call(command: &str, args: Value) -> Result<Value, String> {
            api::call::<Value>(command, args).await.map_err(|e| {
                logging::error!("Failed to complete setup: {e}");
                GENERIC_ERROR.to_string()
            })
        }
        let status = |text: String| {
            self.status.try_set(text);
        };
        let failed = |result: &Value, fallback: &str| {
            result["error"].as_str().filter(|e| !e.is_empty()).unwrap_or(fallback).to_string()
        };

        // Everything is read now: the choices as they were when "Finish setup" was pressed.
        let auto_backup = self.auto_backup.get_untracked();
        let default_ram = self.default_ram.get_untracked();
        let default_port = self.default_port.get_untracked();
        let preset_enabled = self.preset_enabled.get_untracked();
        let preset_type = self.preset_type.get_untracked();
        let preset_name = self.preset_name.get_untracked();
        let preset_version = self.preset_version.get_untracked();
        let preset_ram = self.preset_ram.get_untracked();
        let preset_start = self.preset_start.get_untracked();
        let mut settings = json!({
            "showBootSequence": self.boot.get_untracked(),
            "minimizeToTray": self.tray.get_untracked(),
            "startWithWindows": self.start_with_system.get_untracked(),
            "autoBackup": auto_backup,
            "backupInterval": self.backup_interval.get_untracked(),
            "maxBackups": self.max_backups.get_untracked(),
            "defaultRAM": default_ram,
            "defaultPort": default_port,
            "notifications": {
                "statusChanges": self.status_changes.get_untracked(),
                "crashes": self.crashes.get_untracked(),
                "updates": self.updates.get_untracked(),
            },
        });
        let servers_path = self.servers_path.get_untracked();
        if !servers_path.is_empty() {
            settings["serversDirectory"] = json!(servers_path);
        }
        let backups_path = self.backups_path.get_untracked();
        if auto_backup && !backups_path.is_empty() {
            settings["backupsDirectory"] = json!(backups_path);
        }

        // Small delay to ensure status is visible
        sleep(500).await;
        status("Saving settings...".to_string());
        call("complete_setup", json!({ "settings": settings })).await?;

        if preset_enabled {
            let trimmed = match preset_name.trim() {
                "" => FALLBACK_NAME,
                name => name,
            };
            if !(1024..=65535).contains(&default_port) {
                return Err("Please set a valid default port (1024-65535).".to_string());
            }
            // Each run of whitespace becomes one dash.
            let name = trimmed.split_whitespace().collect::<Vec<_>>().join("-");
            let mut port = default_port;
            status("Checking port availability...".to_string());
            let free = call("find_available_port", json!({ "startPort": default_port })).await?;
            if let Some(found) = free.as_i64().filter(|p| *p != 0) {
                port = found;
                if found != default_port {
                    status(format!("Port {default_port} in use. Using {found}..."));
                    sleep(800).await;
                }
            }

            let server_type = if preset_type == "vanilla" { "vanilla" } else { "paper" };
            let version = match preset_version {
                Some(version) => json!(version),
                None => call("get_versions", json!({ "kind": server_type })).await?[0].clone(),
            };

            status("Downloading server jar...".to_string());
            let created = call("create_server", json!({
                "serverName": name, "serverType": server_type, "version": version, "ramGb": preset_ram,
                "port": port, "manualJarPath": null, "displayName": trimmed,
            })).await?;
            if created["success"] != true {
                return Err(failed(&created, "Failed to create the server."));
            }

            if preset_type == "paper_plugins" {
                status("Installing EssentialsX (from GitHub)...".to_string());
                let result = call("install_essentials", json!({ "serverName": name })).await?;
                if result["success"] != true {
                    logging::warn!("Could not install EssentialsX: {}", failed(&result, ""));
                }
                for (id, plugin) in [("luckperms", "LuckPerms"), ("worldedit", "WorldEdit"), ("chunky", "Chunky")] {
                    status(format!("Installing {plugin}..."));
                    let result = call("install_modrinth_plugin", json!({ "serverName": name, "projectId": id, "minecraftVersion": version })).await?;
                    if result["success"] != true {
                        logging::warn!("Could not install {plugin}: {}", failed(&result, ""));
                    }
                }
            } else if preset_type == "java_bedrock" {
                status("Installing Geyser and Floodgate (Java + Bedrock)...".to_string());
                let result = call("install_geyser_floodgate", json!({ "serverName": name, "serverPort": port })).await?;
                if result["success"] != true {
                    return Err(failed(&result, "Failed to install Geyser/Floodgate."));
                }
            }

            if preset_start {
                status("Starting server...".to_string());
                let started = call("start_server", json!({ "serverName": name, "ramGb": preset_ram })).await?;
                // The server exists either way. Staying here would trap someone whose Java is too old;
                // the server screen shows why it did not start.
                if started["success"] != true {
                    logging::warn!("Server created, but not started: {}", failed(&started, ""));
                }
                sleep(1000).await;
            }
        }

        status("Opening dashboard...".to_string());
        sleep(500).await;
        Ok(())
    }

    fn storage_step(self) -> AnyView {
        view! {
            <div class="wizard-storage-preview" aria-hidden="true">
                <div class="wizard-folder-art">{setup_icon(0)}</div>
                <div class="wizard-folder-tree"><span><i></i>"Servers"</span><span>"Worlds "<b>"·"</b>" Plugins "<b>"·"</b>" Configuration"</span></div>
                <span class="wizard-local-badge">"LOCAL STORAGE"</span>
            </div>
            <div class="wizard-section">
                {folder_field("setup-servers-folder", "Server folder", self.servers_path, move || self.select_folder("Select Servers Directory", self.servers_path))}
                <p class="wizard-field-help">"All your Minecraft server files live here. The default folder works well for most setups."</p>
            </div>
            <div class="wizard-tip"><span aria-hidden="true">"i"</span><p><strong>"A little room to grow"</strong><br />"An SSD with free space is a great home for your worlds. You’ll choose your backup location in the next step."</p></div>
        }.into_any()
    }

    fn defaults_step(self) -> AnyView {
        view! {
            <div class="wizard-section">
                {ram_control("setup-default-ram", self.default_ram, self.max_ram, move |v| self.default_ram.set(v))}
                <p class="wizard-field-help">"A starting allocation for new servers. Each server can have its own setting."</p>
                <div class="wizard-field wizard-port">
                    <label for="setup-default-port">"Default port"</label>
                    <input id="setup-default-port" type="number" min="1024" max="65535"
                        prop:value=move || self.default_port.get().to_string()
                        aria-invalid=move || self.validation_error.get().is_some().to_string()
                        aria-describedby="setup-port-help"
                        on:input=move |e| {
                            let input = event_target::<web_sys::HtmlInputElement>(&e);
                            let next = parse_int(&input.value()).unwrap_or(0);
                            self.default_port.set(next);
                            self.validation_error.set(None);
                            if input.value() != next.to_string() {
                                input.set_value(&next.to_string());
                            }
                        } />
                    <p id="setup-port-help" class="wizard-field-help">"25565 is the standard Minecraft Java port."</p>
                </div>
            </div>
            <div class="wizard-section">
                {preference_row("Automatic backups", "Keep a safety net for your worlds and server files.", toggle(self.auto_backup, "Automatic backups"))}
                {move || self.auto_backup.get().then(|| view! {
                    <div class="wizard-backup-options">
                        {folder_field("setup-backups-folder", "Backup folder", self.backups_path, move || self.select_folder("Select Backups Directory", self.backups_path))}
                        <div class="wizard-field-grid">
                            <div class="wizard-field">
                                <label for="setup-backup-interval">"Back up every "<span>"(hours)"</span></label>
                                {number_input("setup-backup-interval", ("1", "168"), self.backup_interval, |v| v.filter(|n| *n != 0).unwrap_or(24).clamp(1, 168))}
                            </div>
                            <div class="wizard-field">
                                <label for="setup-backup-limit">"Backups to keep"</label>
                                {number_input("setup-backup-limit", ("1", "100"), self.max_backups, |v| v.filter(|n| *n != 0).unwrap_or(10).clamp(1, 100))}
                            </div>
                        </div>
                        <p class="wizard-field-help">"Older backups are removed when this limit is reached."</p>
                    </div>
                })}
            </div>
        }.into_any()
    }

    fn preset_form(self) -> AnyView {
        view! {
            <div class="wizard-presets" role="group" aria-label="Server preset">
                {PRESETS.into_iter().map(|(value, label, description, badge)| view! {
                    <button type="button" aria-pressed=move || (self.preset_type.get() == value).to_string()
                        class=move || if self.preset_type.get() == value { "is-selected" } else { "" }
                        on:click=move |_| if self.preset_type.get_untracked() != value { self.preset_type.set(value) }>
                        <span class="wizard-preset-top"><span class="wizard-radio-dot"></span>{(!badge.is_empty()).then(|| view! { <small>{badge}</small> })}</span>
                        <strong>{label}</strong>
                        <p>{description}</p>
                    </button>
                }).collect_view()}
            </div>
            <div class="wizard-section">
                <div class="wizard-field-grid">
                    <div class="wizard-field">
                        <label for="setup-server-name">"Server name"</label>
                        <input id="setup-server-name" type="text" prop:value=move || self.preset_name.get()
                            on:input=move |e| self.preset_name.set(event_target_value(&e)) placeholder=FALLBACK_NAME />
                    </div>
                    <div class="wizard-field">
                        <label for="setup-server-version">"Minecraft version"</label>
                        <select id="setup-server-version"
                            on:change=move |e| self.preset_version.set(Some(event_target_value(&e)).filter(|v| !v.is_empty()))
                            disabled=move || self.preset_loading.get() || self.preset_versions.with(Vec::is_empty)>
                            <option value="" disabled=true prop:selected=move || self.preset_version.with(Option::is_none)>
                                {move || if self.preset_loading.get() { "Loading versions…" } else { "Choose a version" }}
                            </option>
                            {move || self.preset_versions.get().into_iter().map(|version| {
                                let this = version.clone();
                                view! {
                                    <option value=version.clone() prop:selected=move || self.preset_version.with(|v| v.as_deref() == Some(this.as_str()))>{self.preset_needs.with(|n| javafit::label(&version, n))}</option>
                                }
                            }).collect_view()}
                        </select>
                    </div>
                </div>
                {ram_control("setup-preset-ram", self.preset_ram, self.max_ram, move |v| {
                    self.preset_ram.set(v);
                    self.preset_ram_touched.set(true);
                })}
                {preference_row("Start after setup", "Launch your server as soon as everything is ready.", toggle(self.preset_start, "Start server after setup"))}
            </div>
            {move || self.preset_error.get().map(|message| view! {
                <div class="wizard-error" role="alert">{message}" "<button type="button" on:click=move |_| self.load_versions()>"Try again"</button></div>
            })}
        }.into_any()
    }

    fn presets_step(self) -> AnyView {
        view! {
            <div class="wizard-section">
                {preference_row("Create my first server", "We’ll download and prepare it when you finish setup.", toggle(self.preset_enabled, "Create my first server"))}
            </div>
            {move || if self.preset_enabled.get() {
                untrack(|| self.preset_form())
            } else {
                view! { <div class="wizard-tip"><span aria-hidden="true">"✓"</span><p><strong>"A fresh start"</strong><br />"Your dashboard will be ready for you. Create or import a server whenever you like."</p></div> }.into_any()
            }}
        }.into_any()
    }

    fn behavior_step(self) -> AnyView {
        view! {
            <div class="wizard-section wizard-preferences">
                {preference_row("Startup animation", "A short Nodexity boot sequence when you open the app.", toggle(self.boot, "Show boot sequence"))}
                {preference_row("Keep running in the tray", "Minimize to the system tray so Nodexity stays in the background.", toggle(self.tray, "Minimize to system tray"))}
                {preference_row("Launch at sign-in", "Have Nodexity ready when you sign in to your computer.", toggle(self.start_with_system, "Start at sign-in"))}
            </div>
        }.into_any()
    }

    fn notifications_step(self) -> AnyView {
        view! {
            <div class="wizard-section wizard-preferences">
                {preference_row("Server activity", "Know when a server starts or stops.", toggle(self.status_changes, "Server status changes notifications"))}
                {preference_row("Unexpected crashes", "Get a heads-up if a server needs your attention.", toggle(self.crashes, "Server crashes notifications"))}
                {preference_row("Nodexity updates", "Find out when a new app version is available.", toggle(self.updates, "Update available notifications"))}
            </div>
            <div class="wizard-tip">
                <span aria-hidden="true">"✓"</span>
                <p>
                    <strong>"You’re all set"</strong><br />
                    {move || if self.preset_enabled.get() {
                        let typed = self.preset_name.get();
                        let name = match typed.trim() { "" => FALLBACK_NAME, name => name };
                        format!("We’ll save your choices and prepare {name}. Downloads can take a few minutes.")
                    } else {
                        "We’ll save your choices and take you to your dashboard.".to_string()
                    }}
                </p>
            </div>
        }.into_any()
    }
}

#[component]
pub fn Options(on_complete: Callback<()>) -> impl IntoView {
    let wizard = Wizard::new();
    let Wizard { step, completing, max_ram, default_ram, preset_ram, preset_enabled, preset_type, preset_ram_touched, .. } = wizard;
    wizard.load_settings();
    wizard.load_system_ram();

    Effect::new(move |_| {
        let max = max_ram.get();
        if max > 0 {
            default_ram.update(|v| *v = (*v).min(max));
            preset_ram.update(|v| *v = (*v).min(max));
        }
    });
    Effect::new(move |_| {
        let ram = default_ram.get();
        if !preset_enabled.get() {
            preset_ram_touched.set(false);
            preset_ram.set(ram);
        } else if !preset_ram_touched.get() {
            preset_ram.set(ram);
        }
    });
    Effect::new(move |_| {
        preset_type.track();
        if preset_enabled.get() {
            wizard.load_versions();
        }
    });

    let scroller = NodeRef::<html::Div>::new();
    let heading = NodeRef::<html::H1>::new();
    // A new step starts at the top, with its heading focused.
    Effect::new(move |previous: Option<usize>| {
        let index = step.get();
        if let Some(element) = scroller.get_untracked() {
            element.set_scroll_top(0);
        }
        if previous.is_some_and(|p| p != index) {
            set_timeout(move || {
                if let Some(element) = scroller.try_get_untracked().flatten() {
                    element.set_scroll_top(0);
                }
                if let Some(element) = heading.try_get_untracked().flatten() {
                    let options = web_sys::FocusOptions::new();
                    options.set_prevent_scroll(true);
                    let _ = element.focus_with_options(&options);
                }
            }, Duration::from_millis(if super::reduced_motion() { 0 } else { 220 }));
        }
        index
    });

    let last = STEPS.len() - 1;
    let moved = StoredValue::new(false);
    let page = move || {
        let index = step.get();
        let current = &STEPS[index];
        // The first page shown does not slide in.
        let animation = if index == 0 && !moved.get_value() {
            "wizard-step-first"
        } else if wizard.back.get_untracked() {
            "wizard-step-back"
        } else {
            ""
        };
        moved.set_value(true);
        // Building a step must not make this closure depend on what the step reads.
        let body = untrack(|| match index {
            0 => wizard.storage_step(),
            1 => wizard.defaults_step(),
            2 => wizard.presets_step(),
            3 => wizard.behavior_step(),
            _ => wizard.notifications_step(),
        });
        view! {
            <div class=format!("wizard-step {animation}")>
                <div class="wizard-page-heading">
                    <span class="wizard-page-icon">{setup_icon(index)}</span>
                    <span class="wizard-eyebrow">{current.label}</span>
                    <h1 node_ref=heading tabindex="-1">{current.title}</h1>
                    <p>{current.description}</p>
                </div>
                {body}
                {move || wizard.preset_error.get().filter(|_| index != 2).map(|message| view! { <div class="wizard-error" role="alert">{message}</div> })}
            </div>
        }
    };

    view! {
        <main class="setup-wizard fade-in">
            <section class="wizard-shell" aria-label="Configure Nodexity" aria-busy=move || completing.get().to_string()>
                <aside class="wizard-sidebar">
                    <div class="wizard-brand"><img class="wizard-brand-symbol" src="/art/logo.png" alt="" />" NODEXITY"</div>
                    <div class="wizard-sidebar-intro"><span class="wizard-eyebrow">"MAKE YOURSELF AT HOME"</span><h2>"Your setup."<br />"Your way."</h2><p>"A few choices now."<br />"More time playing later."</p></div>
                    <nav aria-label="Setup steps">
                        <ol>
                            {STEPS.iter().enumerate().map(|(index, item)| view! {
                                <li class=move || format!("{} {}",
                                    if index == step.get() { "is-current" } else { "" },
                                    if index < step.get() { "is-finished" } else { "" })>
                                    <button type="button" disabled=move || { index > step.get() || completing.get() }
                                        aria-current=move || (index == step.get()).then_some("step")
                                        on:click=move |_| if index < step.get_untracked() { wizard.go_back_to(index) }>
                                        <span class="wizard-step-number">{move || if index < step.get() { "✓".to_string() } else { format!("0{}", index + 1) }}</span>
                                        <span><strong>{item.label}</strong><small>{item.detail}</small></span>
                                        {move || (index == step.get()).then(|| view! { <span class="wizard-current-dot"></span> })}
                                    </button>
                                </li>
                            }).collect_view()}
                        </ol>
                    </nav>
                    <div class="wizard-sidebar-note"><span aria-hidden="true">"↺"</span><p>"Nothing is set in stone."<br />"Change these anytime in Settings."</p></div>
                </aside>

                <div class="wizard-main">
                    <header class="wizard-topbar"><span class="wizard-eyebrow">"FIRST-TIME SETUP"</span><span>"Step "<strong>{move || step.get() + 1}</strong>" / "{STEPS.len()}</span></header>
                    <div class="wizard-progress" aria-hidden="true"><div style:width=move || format!("{}%", (step.get() + 1) * 100 / STEPS.len())></div></div>
                    <div node_ref=scroller class="wizard-content custom-scrollbar">
                        {page}
                    </div>
                    <footer class="wizard-footer">
                        <div>
                            {move || if step.get() > 0 {
                                view! {
                                    <button type="button" class="wizard-back" disabled=move || completing.get()
                                        on:click=move |_| wizard.go_back_to(step.get_untracked().saturating_sub(1))>
                                        <span aria-hidden="true">"←"</span>" Back"
                                    </button>
                                }.into_any()
                            } else {
                                view! { <span class="wizard-footer-note">"Let’s make room for great worlds."</span> }.into_any()
                            }}
                        </div>
                        <div class="wizard-footer-action">
                            {move || wizard.validation_error.get().map(|message| view! { <span class="wizard-validation" role="alert">{message}</span> })}
                            <button type="button" class="wizard-next"
                                on:click=move |_| if step.get_untracked() < last { wizard.next_step() } else { wizard.complete(on_complete) }
                                disabled=move || completing.get() || (preset_enabled.get() && step.get() >= 2
                                    && (wizard.preset_loading.get() || wizard.preset_version.with(Option::is_none)))>
                                {move || if completing.get() { "Setting up…" } else if step.get() == last { "Finish setup" } else { "Continue" }}
                                <span aria-hidden="true">"→"</span>
                            </button>
                        </div>
                    </footer>
                </div>
                {move || completing.get().then(|| view! {
                    <div class="wizard-saving"><SetupProgress status=wizard.status title="Bringing your setup to life" /></div>
                })}
            </section>
        </main>
    }
}
