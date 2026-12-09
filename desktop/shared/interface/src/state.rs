//! What every screen shares: settings, notifications and the server list.
use crate::api;
use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashMap, time::Duration};

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    /// `RUNNING`, `STARTING` or `STOPPED`.
    pub status: String,
    #[serde(default)]
    pub port: u32,
    #[serde(default, rename = "ramGB")]
    pub ram_gb: Option<f64>,
    #[serde(default)]
    pub server_type: Option<String>,
    #[serde(default)]
    pub last_start_error: Option<String>,
    /// Chosen symbol and colour; without them both are picked from the server's id.
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    /// The user's own picture, as a small `data:` PNG; shown instead of the symbol.
    #[serde(default)]
    pub icon_image: Option<String>,
    /// What friends outside the network type, e.g. a playit.gg address.
    #[serde(default)]
    pub public_address: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Success,
    Error,
    Info,
}

#[derive(Clone)]
pub struct Toast {
    pub id: u32,
    pub tone: Tone,
    pub title: String,
    pub message: String,
}

#[derive(Clone, Copy)]
pub struct App {
    /// The whole settings object, as `get_app_settings` returns it.
    pub settings: RwSignal<Value>,
    pub servers: RwSignal<Vec<Server>>,
    /// False until the first server list has arrived.
    pub servers_loaded: RwSignal<bool>,
    /// Which optional parts the app itself was built with (`app_parts`); `None` until known.
    pub parts: RwSignal<Option<Value>>,
    /// `{ installed, version }`, `Null` while checking.
    pub java: RwSignal<Value>,
    pub toasts: RwSignal<Vec<Toast>>,
    /// Servers the user just asked to stop, so their stopping is not reported as a crash.
    user_stops: StoredValue<HashMap<String, f64>>,
    notified: StoredValue<HashMap<String, f64>>,
    next_toast: StoredValue<u32>,
    /// Saves still waiting for their reply. Older values must not overwrite newer typing.
    saving: StoredValue<u32>,
}

impl App {
    pub fn new() -> Self {
        Self {
            settings: RwSignal::new(Value::Null),
            servers: RwSignal::new(Vec::new()),
            servers_loaded: RwSignal::new(false),
            parts: RwSignal::new(None),
            java: RwSignal::new(Value::Null),
            toasts: RwSignal::new(Vec::new()),
            user_stops: StoredValue::new(HashMap::new()),
            notified: StoredValue::new(HashMap::new()),
            next_toast: StoredValue::new(0),
            saving: StoredValue::new(0),
        }
    }

    pub fn setting_bool(&self, key: &str, default: bool) -> bool {
        self.settings.with(|s| s[key].as_bool().unwrap_or(default))
    }

    /// Saves the given keys; the backend answers with the full settings.
    pub fn save_settings(&self, changes: Value) {
        let settings = self.settings;
        settings.update(|s| {
            if let (Some(all), Some(new)) = (s.as_object_mut(), changes.as_object()) {
                all.extend(new.clone());
            }
        });
        let saving = self.saving;
        saving.update_value(|n| *n += 1);
        spawn_local(async move {
            let reply = api::call::<Value>("save_app_settings", json!({ "settings": changes })).await;
            saving.try_update_value(|n| *n -= 1);
            if let (Ok(saved), Some(0)) = (reply, saving.try_get_value()) {
                settings.try_set(saved);
            }
        });
    }

    pub fn notify(&self, tone: Tone, title: impl Into<String>, message: impl Into<String>) {
        let id = self.next_toast.get_value() + 1;
        self.next_toast.set_value(id);
        let toasts = self.toasts;
        toasts.update(|all| all.push(Toast { id, tone, title: title.into(), message: message.into() }));
        set_timeout(move || { toasts.try_update(|all| all.retain(|t| t.id != id)); }, Duration::from_millis(4500));
    }

    pub fn check_java(&self) {
        let java = self.java;
        java.set(Value::Null);
        spawn_local(async move {
            let found = api::call::<Value>("check_java", json!({})).await.unwrap_or(json!({ "installed": false }));
            java.try_set(found);
        });
    }

    pub async fn refresh_servers(self) {
        if let Ok(list) = api::call::<Vec<Server>>("list_servers", json!({})).await {
            let Some(old) = self.servers.try_get_untracked() else { return };
            if self.servers_loaded.get_untracked() {
                self.report_changes(&old, &list);
            }
            if old != list {
                self.servers.set(list);
            }
        }
        if self.servers_loaded.try_get_untracked() == Some(false) {
            self.servers_loaded.set(true);
        }
    }

    /// Start, stop, restart, kill or delete: marks stops as wanted and refreshes afterwards.
    pub async fn server_action(self, command: &'static str, server_name: String, ram_gb: Option<f64>) -> Value {
        if matches!(command, "stop_server" | "restart_server" | "kill_server") {
            self.user_stops.update_value(|m| { m.insert(server_name.clone(), js_sys::Date::now()); });
        }
        let result = api::reply(command, json!({ "serverName": server_name, "ramGb": ram_gb })).await;
        if result["success"] == true {
            self.refresh_servers().await;
        }
        result
    }

    fn report_changes(&self, old: &[Server], new: &[Server]) {
        // Only the main window speaks: it alone knows which stops the person asked for.
        if crate::app::in_part_window() {
            return;
        }
        let wanted = self.settings.with_untracked(|s| s["notifications"].clone());
        if !wanted.is_object() {
            return;
        }
        let now = js_sys::Date::now();
        for next in new {
            let Some(before) = old.iter().find(|s| s.id == next.id) else { continue };
            if before.status == next.status {
                continue;
            }
            let user_stopped = self.user_stops.with_value(|m| m.get(&next.id).is_some_and(|t| now - t < 15_000.0));
            let crashed = before.status == "RUNNING" && next.status == "STOPPED" && !user_stopped;
            let (tone, title, message) = if crashed && wanted["crashes"] == true {
                (Tone::Error, "Server crash detected", format!("{} stopped unexpectedly.", next.name))
            } else if wanted["statusChanges"] != false && next.status == "RUNNING" {
                (Tone::Success, "Server started", format!("{} is now running.", next.name))
            } else if wanted["statusChanges"] != false && next.status == "STOPPED" {
                (Tone::Info, "Server stopped", format!("{} has stopped.", next.name))
            } else {
                continue;
            };
            let key = format!("{}:{title}", next.id);
            if self.notified.with_value(|m| m.get(&key).is_some_and(|t| now - t < 45_000.0)) {
                continue;
            }
            self.notified.update_value(|m| { m.insert(key, now); });
            self.notify(tone, title, message);
        }
    }

    /// Loads settings and keeps the server list current for as long as the app runs.
    /// Whether this copy of the app has an optional part ("launcher" or "ark"). The screens are
    /// always built with both, so the app decides.
    pub fn part_on(&self, name: &str) -> bool {
        self.parts.with_untracked(|p| p.as_ref().map_or(true, |p| p[name] != false))
    }

    pub fn start(self) {
        spawn_local(async move {
            self.parts.set(Some(api::call::<Value>("app_parts", json!({})).await.unwrap_or(json!({}))));
        });
        spawn_local(async move {
            let loaded = api::call::<Value>("get_app_settings", json!({})).await.unwrap_or(json!({}));
            self.settings.set(loaded);
        });
        api::listen("app-settings-updated", move |updated| {
            if self.saving.try_get_value() == Some(0) {
                self.settings.try_set(updated);
            }
        });
        self.check_java();
        let timer = StoredValue::new_local(None::<IntervalHandle>);
        let rate = Memo::new(move |_| self.settings.with(|s| s["statusRefreshRate"].as_f64().unwrap_or(2.0).clamp(1.0, 10.0)));
        Effect::new(move |_| {
            let every = Duration::from_secs_f64(rate.get());
            if let Some(old) = timer.get_value() {
                old.clear();
            }
            spawn_local(self.refresh_servers());
            timer.set_value(set_interval_with_handle(move || spawn_local(self.refresh_servers()), every).ok());
        });
    }
}

pub fn use_app() -> App {
    expect_context::<App>()
}
