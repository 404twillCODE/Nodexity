//! What the ARK screens share: the server list, which page is open, and notices.
use super::api::{rpc, sleep};
use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Launch {
    pub game: String,
    pub map: String,
    pub session_name: String,
    pub server_password: String,
    pub admin_password: String,
    pub port: u16,
    pub query_port: u16,
    pub rcon_port: u16,
    pub rcon_enabled: bool,
    pub max_players: u32,
    pub mods: Vec<String>,
    pub cluster_id: Option<String>,
    pub battleye: bool,
    pub extra: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Srv {
    pub id: String,
    pub name: String,
    pub dir: String,
    pub icon: String,
    pub color: String,
    pub installed: bool,
    pub backup_keep: usize,
    pub status: String,
    #[serde(rename = "gameName")]
    pub game_name: String,
    #[serde(rename = "mapName")]
    pub map_name: String,
    pub error: Option<String>,
    #[serde(rename = "launchLine")]
    pub launch_line: String,
    #[serde(rename = "modSource")]
    pub mod_source: String,
    pub launch: Launch,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct MapInfo {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GameInfo {
    pub id: String,
    pub name: String,
    pub supported: bool,
    pub reason: Option<String>,
    #[serde(rename = "needDiskGb")]
    pub need_disk_gb: u64,
    #[serde(rename = "needRamGb")]
    pub need_ram_gb: u64,
    pub maps: Vec<MapInfo>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ClusterServer {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Cluster {
    pub id: String,
    pub dir: String,
    pub game: String,
    pub servers: Vec<ClusterServer>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Route {
    Home,
    Server(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub text: String,
    pub bad: bool,
    pub n: u32,
}

#[derive(Clone, Copy)]
pub struct Ark {
    pub servers: RwSignal<Vec<Srv>>,
    pub games: RwSignal<Vec<GameInfo>>,
    pub clusters: RwSignal<Vec<Cluster>>,
    pub route: RwSignal<Route>,
    pub creating: RwSignal<bool>,
    pub toast: RwSignal<Option<Toast>>,
    pub loaded: RwSignal<bool>,
    pub root: RwSignal<String>,
    counter: StoredValue<u32>,
}

impl Ark {
    pub fn new() -> Ark {
        Ark {
            servers: RwSignal::new(vec![]), games: RwSignal::new(vec![]), clusters: RwSignal::new(vec![]),
            route: RwSignal::new(Route::Home), creating: RwSignal::new(false), toast: RwSignal::new(None),
            loaded: RwSignal::new(false), root: RwSignal::new(String::new()), counter: StoredValue::new(0),
        }
    }

    pub async fn refresh(self) {
        let Ok(v) = rpc("overview", json!({})).await else { return };
        // The part may have been closed while the call was away.
        if self.root.try_get_untracked().is_none() { return; }
        let parse = |k: &str| v.get(k).cloned().unwrap_or(Value::Null);
        if let Ok(s) = serde_json::from_value::<Vec<Srv>>(parse("servers")) {
            // Only touch the signal when something changed, so screens do not redraw for nothing.
            if self.servers.with_untracked(|old| *old != s) { self.servers.set(s); }
        }
        if let Ok(g) = serde_json::from_value::<Vec<GameInfo>>(parse("games")) {
            if self.games.with_untracked(|old| *old != g) { self.games.set(g); }
        }
        if let Ok(c) = serde_json::from_value::<Vec<Cluster>>(parse("clusters")) {
            if self.clusters.with_untracked(|old| *old != c) { self.clusters.set(c); }
        }
        if let Some(r) = v["root"].as_str() { self.root.set(r.to_string()); }
        self.loaded.set(true);
    }

    /// Puts text on the clipboard and says so.
    pub fn copy(self, text: &str) {
        super::api::copy_text(text);
        self.say("Copied", false);
    }

    pub fn say(self, text: impl Into<String>, bad: bool) {
        let Some(n) = self.counter.try_update_value(|c| { *c += 1; *c }) else { return };
        let _ = self.toast.try_set(Some(Toast { text: text.into(), bad, n }));
        spawn_local(async move {
            sleep(if bad { 7000 } else { 3500 }).await;
            if self.toast.try_with_untracked(|t| t.as_ref().is_some_and(|t| t.n == n)) == Some(true) { let _ = self.toast.try_set(None); }
        });
    }

    pub fn server(self, id: &str) -> Option<Srv> {
        self.servers.with(|all| all.iter().find(|s| s.id == id).cloned())
    }

    /// Runs a call in the background, says what went wrong in plain words, then refreshes.
    pub fn act(self, name: &'static str, args: Value, done: Option<&'static str>) {
        spawn_local(async move {
            match rpc(name, args).await {
                Ok(_) => { if let Some(t) = done { self.say(t, false); } }
                Err(e) => self.say(e, true),
            }
            self.refresh().await;
        });
    }
}

pub fn status_words(status: &str) -> &'static str {
    match status {
        "not-installed" => "Not installed",
        "installing" => "Installing",
        "starting" => "Starting",
        "running" => "Running",
        "stopping" => "Stopping",
        _ => "Stopped",
    }
}

/// The status as a style word: the shared styles know running, starting and stopped.
pub fn status_class(status: &str) -> &'static str {
    match status {
        "running" => "is-running",
        "starting" | "installing" | "stopping" => "is-starting",
        _ => "is-stopped",
    }
}
